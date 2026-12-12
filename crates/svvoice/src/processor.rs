use std::cell::{Cell, RefCell};
use std::fmt;
use std::rc::Rc;

use serde::{Deserialize, Serialize};

use crate::buffer::AudioBufferStore;
use crate::cancellation::{CancellationSource, CancellationToken};
use crate::channel::{BoundedSender, SendOrCancelError, TrySendError, send_or_cancel};
use crate::error::{VoiceError, VoiceErrorKind};
use crate::event::VoiceEvent;
use crate::frame::{ControlFrame, DataFrame};
use crate::ids::{BufferId, Epoch, NodeId};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProcessorCapabilities {
    pub accepts_user_audio: bool,
    pub emits_assistant_audio: bool,
    pub emits_text: bool,
    pub emits_tool_calls: bool,
    pub handles_interrupt: bool,
}

impl ProcessorCapabilities {
    pub const NONE: Self = Self {
        accepts_user_audio: false,
        emits_assistant_audio: false,
        emits_text: false,
        emits_tool_calls: false,
        handles_interrupt: false,
    };
}

impl Default for ProcessorCapabilities {
    fn default() -> Self {
        Self::NONE
    }
}

/// Runtime-owned processor context.
///
/// Processors communicate through this context instead of receiving raw queue
/// handles. Data emission is cancellation-aware; control and event emission
/// are non-blocking and scheduler-owned.
#[derive(Debug)]
pub struct ProcessorContext {
    node_id: NodeId,
    current_epoch: Epoch,
    cancellation: CancellationToken,
    ports: ProcessorContextPorts,
}

impl ProcessorContext {
    pub fn new(node_id: impl Into<NodeId>, current_epoch: Epoch) -> Self {
        let cancellation = CancellationSource::new().token();
        Self::with_ports(
            node_id,
            current_epoch,
            cancellation,
            ProcessorContextPorts::default(),
        )
    }

    pub fn with_ports(
        node_id: impl Into<NodeId>,
        current_epoch: Epoch,
        cancellation: CancellationToken,
        ports: ProcessorContextPorts,
    ) -> Self {
        Self {
            node_id: node_id.into(),
            current_epoch,
            cancellation,
            ports,
        }
    }

    pub fn node_id(&self) -> &NodeId {
        &self.node_id
    }

    pub fn current_epoch(&self) -> Epoch {
        self.current_epoch
    }

    pub fn cancellation(&self) -> CancellationToken {
        self.cancellation.clone()
    }

    pub async fn emit_data(&mut self, data: DataFrame) -> Result<(), VoiceError> {
        let Some(output) = self.ports.data_output.as_ref() else {
            return Err(missing_port_error("data output"));
        };
        let cancellation = self.cancellation.clone();

        output.send(data, &cancellation).await
    }

    pub fn emit_control(&mut self, control: ControlFrame) -> Result<(), VoiceError> {
        let Some(sender) = self.ports.control_output.as_ref() else {
            return Err(missing_port_error("control output"));
        };

        sender.try_send(control).map_err(map_control_send_error)
    }

    pub fn emit_event(&mut self, event: VoiceEvent) -> Result<(), VoiceError> {
        let Some(sink) = self.ports.event_sink.as_ref() else {
            return Err(missing_port_error("event sink"));
        };

        sink.push(event);
        Ok(())
    }

    pub(crate) fn set_current_epoch(&mut self, current_epoch: Epoch) {
        self.current_epoch = current_epoch;
    }

    pub(crate) fn set_cancellation(&mut self, cancellation: CancellationToken) {
        self.cancellation = cancellation;
    }
}

#[derive(Debug, Default)]
pub struct ProcessorContextPorts {
    data_output: Option<ProcessorDataOutput>,
    control_output: Option<BoundedSender<ControlFrame>>,
    event_sink: Option<ProcessorEventSink>,
}

impl ProcessorContextPorts {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn with_data_output(mut self, sender: BoundedSender<DataFrame>) -> Self {
        self.data_output = Some(ProcessorDataOutput::new(sender));
        self
    }

    pub(crate) fn with_scheduler_data_output(mut self, output: ProcessorDataOutput) -> Self {
        self.data_output = Some(output);
        self
    }

    pub fn with_control_output(mut self, sender: BoundedSender<ControlFrame>) -> Self {
        self.control_output = Some(sender);
        self
    }

    pub fn with_event_sink(mut self, sink: ProcessorEventSink) -> Self {
        self.event_sink = Some(sink);
        self
    }
}

pub(crate) type SharedAudioBufferStore = Rc<RefCell<Box<dyn AudioBufferStore>>>;

#[derive(Clone)]
pub(crate) struct DataFrameReclaimer {
    store: SharedAudioBufferStore,
    reclaim_error_count: Rc<Cell<u64>>,
}

impl DataFrameReclaimer {
    pub(crate) fn new(store: SharedAudioBufferStore, reclaim_error_count: Rc<Cell<u64>>) -> Self {
        Self {
            store,
            reclaim_error_count,
        }
    }

    pub(crate) fn release_data_frame(&self, data: &DataFrame) -> Result<(), VoiceError> {
        let Some(buffer) = data_audio_buffer(data) else {
            return Ok(());
        };

        self.store
            .borrow_mut()
            .release(buffer)
            .map_err(|error| self.reclaim_error(buffer, error))
    }

    fn reclaim_error(&self, buffer: BufferId, error: VoiceError) -> VoiceError {
        self.reclaim_error_count
            .set(self.reclaim_error_count.get().saturating_add(1));
        VoiceError::new(
            VoiceErrorKind::Internal,
            format!(
                "failed to reclaim dropped audio buffer {:?}: {}",
                buffer, error.message
            ),
        )
    }
}

impl fmt::Debug for DataFrameReclaimer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("DataFrameReclaimer")
            .field("reclaim_error_count", &self.reclaim_error_count.get())
            .finish_non_exhaustive()
    }
}

pub(crate) struct ProcessorDataOutput {
    sender: BoundedSender<DataFrame>,
    current_epoch: Option<Rc<Cell<Epoch>>>,
    reclaimer: Option<DataFrameReclaimer>,
    stale_assistant_audio_count: Option<Rc<Cell<u64>>>,
    gate_assistant_audio: bool,
}

impl ProcessorDataOutput {
    pub(crate) fn new(sender: BoundedSender<DataFrame>) -> Self {
        Self {
            sender,
            current_epoch: None,
            reclaimer: None,
            stale_assistant_audio_count: None,
            gate_assistant_audio: false,
        }
    }

    pub(crate) fn with_epoch_gate(
        mut self,
        current_epoch: Rc<Cell<Epoch>>,
        stale_assistant_audio_count: Rc<Cell<u64>>,
    ) -> Self {
        self.current_epoch = Some(current_epoch);
        self.stale_assistant_audio_count = Some(stale_assistant_audio_count);
        self.gate_assistant_audio = true;
        self
    }

    pub(crate) fn with_reclaimer(mut self, reclaimer: DataFrameReclaimer) -> Self {
        self.reclaimer = Some(reclaimer);
        self
    }

    async fn send(
        &self,
        data: DataFrame,
        cancellation: &CancellationToken,
    ) -> Result<(), VoiceError> {
        if self.should_drop_stale_assistant_audio(&data) {
            self.increment_stale_assistant_audio_count();
            self.release_owned_data_frame(&data)?;
            return Ok(());
        }

        match send_or_cancel(&self.sender, data, cancellation).await {
            Ok(()) => Ok(()),
            Err(SendOrCancelError::Cancelled(data)) => {
                self.release_owned_data_frame(&data)?;
                Err(cancelled_send_error())
            }
            Err(SendOrCancelError::Closed(data)) => {
                self.release_owned_data_frame(&data)?;
                Err(closed_send_error())
            }
        }
    }

    fn should_drop_stale_assistant_audio(&self, data: &DataFrame) -> bool {
        if !self.gate_assistant_audio {
            return false;
        }

        let Some(current_epoch) = self.current_epoch.as_ref() else {
            return false;
        };

        matches!(
            data,
            DataFrame::AssistantAudio { audio, .. } if audio.epoch != current_epoch.get()
        )
    }

    fn increment_stale_assistant_audio_count(&self) {
        if let Some(counter) = self.stale_assistant_audio_count.as_ref() {
            counter.set(counter.get().saturating_add(1));
        }
    }

    fn release_owned_data_frame(&self, data: &DataFrame) -> Result<(), VoiceError> {
        if data_audio_buffer(data).is_none() {
            return Ok(());
        }

        let Some(reclaimer) = self.reclaimer.as_ref() else {
            return Err(missing_audio_reclaimer_error());
        };

        reclaimer.release_data_frame(data)
    }
}

impl fmt::Debug for ProcessorDataOutput {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ProcessorDataOutput")
            .field("capacity", &self.sender.capacity())
            .field("len", &self.sender.len())
            .field("gate_assistant_audio", &self.gate_assistant_audio)
            .finish_non_exhaustive()
    }
}

#[derive(Clone, Default)]
pub struct ProcessorEventSink {
    events: Rc<RefCell<Vec<VoiceEvent>>>,
}

impl ProcessorEventSink {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn push(&self, event: VoiceEvent) {
        self.events.borrow_mut().push(event);
    }

    pub fn snapshot(&self) -> Vec<VoiceEvent> {
        self.events.borrow().clone()
    }

    pub fn len(&self) -> usize {
        self.events.borrow().len()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

impl fmt::Debug for ProcessorEventSink {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ProcessorEventSink")
            .field("len", &self.len())
            .finish_non_exhaustive()
    }
}

#[async_trait::async_trait(?Send)]
pub trait FrameProcessor {
    fn node_id(&self) -> &NodeId;

    fn capabilities(&self) -> ProcessorCapabilities {
        ProcessorCapabilities::NONE
    }

    async fn on_start(&mut self, _ctx: &mut ProcessorContext) -> Result<(), VoiceError> {
        Ok(())
    }

    async fn on_control(
        &mut self,
        _control: ControlFrame,
        _ctx: &mut ProcessorContext,
    ) -> Result<(), VoiceError> {
        if self.capabilities().handles_interrupt {
            Err(VoiceError::new(
                VoiceErrorKind::Internal,
                "processor declares interrupt handling but does not override on_control",
            ))
        } else {
            Ok(())
        }
    }

    async fn on_data(
        &mut self,
        _data: DataFrame,
        _ctx: &mut ProcessorContext,
    ) -> Result<(), VoiceError> {
        Ok(())
    }

    async fn on_stop(&mut self, _ctx: &mut ProcessorContext) -> Result<(), VoiceError> {
        Ok(())
    }
}

fn missing_port_error(port: &'static str) -> VoiceError {
    VoiceError::new(
        VoiceErrorKind::Internal,
        format!("ProcessorContext missing scheduler-owned {port}"),
    )
}

fn missing_audio_reclaimer_error() -> VoiceError {
    VoiceError::new(
        VoiceErrorKind::Internal,
        "processor dropped an owned audio frame without a scheduler audio buffer store",
    )
}

fn cancelled_send_error() -> VoiceError {
    VoiceError::new(
        VoiceErrorKind::Cancelled,
        "processor data emission was cancelled",
    )
}

fn closed_send_error() -> VoiceError {
    VoiceError::new(
        VoiceErrorKind::ChannelClosed,
        "processor data output channel is closed",
    )
}

fn data_audio_buffer(data: &DataFrame) -> Option<BufferId> {
    match data {
        DataFrame::UserAudio { audio, .. } | DataFrame::AssistantAudio { audio, .. } => {
            Some(audio.buffer)
        }
        DataFrame::AssistantAudioEnd { .. }
        | DataFrame::TextDelta { .. }
        | DataFrame::ToolCall { .. }
        | DataFrame::ToolResult { .. } => None,
    }
}

fn map_control_send_error(error: TrySendError<ControlFrame>) -> VoiceError {
    match error {
        TrySendError::Closed(_) => VoiceError::new(
            VoiceErrorKind::ChannelClosed,
            "processor control output channel is closed",
        ),
        TrySendError::Full(_) => VoiceError::new(
            VoiceErrorKind::Internal,
            "processor control output queue is full",
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::audio::{AudioFormat, AudioFrameRef, AudioFrameShape, AudioSource, SampleRange};
    use crate::buffer::{AudioBufferStore, MemoryAudioBufferStore};
    use crate::channel::{TryRecvError, bounded_channel};
    use crate::event::SessionLifecycleState;
    use crate::frame::{FrameSource, TextRole};
    use crate::ids::{FrameSeq, SessionId, TurnId};
    use crate::time::VoiceInstant;
    use std::cell::{Cell, RefCell};
    use std::future::Future;
    use std::pin::Pin;
    use std::rc::Rc;
    use std::sync::Arc;
    use std::task::{Context, Poll, Wake, Waker};

    struct TestProcessor {
        id: NodeId,
    }

    impl TestProcessor {
        fn new(id: &str) -> Self {
            Self {
                id: NodeId::from(id),
            }
        }
    }

    #[async_trait::async_trait(?Send)]
    impl FrameProcessor for TestProcessor {
        fn node_id(&self) -> &NodeId {
            &self.id
        }
    }

    fn assert_frame_processor<T: FrameProcessor>() {}

    #[derive(Debug)]
    struct CountWake;

    impl Wake for CountWake {
        fn wake(self: Arc<Self>) {}

        fn wake_by_ref(self: &Arc<Self>) {}
    }

    fn test_waker() -> Waker {
        Waker::from(Arc::new(CountWake))
    }

    fn poll_ready<F: Future>(mut future: Pin<&mut F>) -> F::Output {
        let waker = test_waker();
        let mut cx = Context::from_waker(&waker);
        match future.as_mut().poll(&mut cx) {
            Poll::Ready(output) => output,
            Poll::Pending => panic!("future should be immediately ready in this test"),
        }
    }

    fn poll_once<F: Future>(mut future: Pin<&mut F>) -> Poll<F::Output> {
        let waker = test_waker();
        let mut cx = Context::from_waker(&waker);
        future.as_mut().poll(&mut cx)
    }

    fn text_frame(text: &str) -> DataFrame {
        DataFrame::TextDelta {
            role: TextRole::Assistant,
            turn_id: TurnId::from("turn"),
            epoch: Epoch::ZERO,
            text: text.to_owned(),
            is_final: false,
            source: FrameSource {
                node_id: Some(NodeId::from("processor")),
                sequence: FrameSeq::new(1),
                emitted_at: VoiceInstant::ZERO,
            },
        }
    }

    fn assistant_audio_frame(buffer: BufferId) -> DataFrame {
        DataFrame::AssistantAudio {
            audio: AudioFrameRef::new(
                buffer,
                SampleRange::full(16),
                AudioFormat::F32Mono16k,
                Epoch::ZERO,
                VoiceInstant::ZERO,
                AudioSource::Synthesizer,
            ),
            source: FrameSource {
                node_id: Some(NodeId::from("processor")),
                sequence: FrameSeq::new(1),
                emitted_at: VoiceInstant::ZERO,
            },
        }
    }

    fn shared_store_with_one_buffer() -> (SharedAudioBufferStore, BufferId) {
        let mut store = MemoryAudioBufferStore::new();
        let buffer = store
            .acquire(AudioFrameShape::new(AudioFormat::F32Mono16k, 16))
            .expect("buffer acquire should succeed");
        (
            Rc::new(RefCell::new(Box::new(store) as Box<dyn AudioBufferStore>)),
            buffer,
        )
    }

    #[test]
    fn frame_processor_can_be_implemented_by_test_processor() {
        assert_frame_processor::<TestProcessor>();

        let processor = TestProcessor::new("test");

        assert_eq!(processor.node_id(), &NodeId::from("test"));
        assert_eq!(processor.capabilities(), ProcessorCapabilities::NONE);
    }

    #[test]
    fn processor_context_exposes_identity_and_epoch() {
        let ctx = ProcessorContext::new("llm", Epoch::new(7));

        assert_eq!(ctx.node_id(), &NodeId::from("llm"));
        assert_eq!(ctx.current_epoch(), Epoch::new(7));
    }

    #[test]
    fn processor_context_exposes_cancellation_token_read_only() {
        let source = CancellationSource::new();
        let token = source.token();
        let ctx = ProcessorContext::with_ports(
            "llm",
            Epoch::new(7),
            token,
            ProcessorContextPorts::default(),
        );

        assert!(!ctx.cancellation().is_cancelled());
        source.cancel("interrupt");
        assert!(ctx.cancellation().is_cancelled());
        assert_eq!(ctx.current_epoch(), Epoch::new(7));
    }

    #[test]
    fn processor_context_emits_data_through_cancellation_aware_output() {
        let (sender, receiver) = bounded_channel(1).expect("data channel");
        let source = CancellationSource::new();
        let mut ctx = ProcessorContext::with_ports(
            "tts",
            Epoch::ZERO,
            source.token(),
            ProcessorContextPorts::new().with_data_output(sender),
        );
        let mut emit = Box::pin(ctx.emit_data(text_frame("hello")));

        poll_ready(emit.as_mut()).expect("emit should succeed");

        assert!(matches!(
            receiver.try_recv(),
            Ok(DataFrame::TextDelta { text, .. }) if text == "hello"
        ));
    }

    #[test]
    fn cancelled_processor_context_data_emit_returns_cancelled_error() {
        let (sender, receiver) = bounded_channel(1).expect("data channel");
        let source = CancellationSource::new();
        source.cancel("interrupt");
        let mut ctx = ProcessorContext::with_ports(
            "tts",
            Epoch::ZERO,
            source.token(),
            ProcessorContextPorts::new().with_data_output(sender),
        );
        let mut emit = Box::pin(ctx.emit_data(text_frame("stale")));

        let error = poll_ready(emit.as_mut()).expect_err("emit should be cancelled");

        assert_eq!(error.kind, VoiceErrorKind::Cancelled);
        assert_eq!(receiver.try_recv(), Err(TryRecvError::Empty));
    }

    #[test]
    fn cancelled_processor_context_audio_emit_reclaims_unsent_frame() {
        let (sender, receiver) = bounded_channel(1).expect("data channel");
        sender
            .try_send(text_frame("occupy-capacity"))
            .expect("initial send should fill queue");
        let source = CancellationSource::new();
        let (store, buffer) = shared_store_with_one_buffer();
        let reclaim_errors = Rc::new(Cell::new(0));
        let output = ProcessorDataOutput::new(sender).with_reclaimer(DataFrameReclaimer::new(
            Rc::clone(&store),
            Rc::clone(&reclaim_errors),
        ));
        let mut ctx = ProcessorContext::with_ports(
            "tts",
            Epoch::ZERO,
            source.token(),
            ProcessorContextPorts::new().with_scheduler_data_output(output),
        );
        let mut emit = Box::pin(ctx.emit_data(assistant_audio_frame(buffer)));

        assert!(matches!(poll_once(emit.as_mut()), Poll::Pending));

        source.cancel("interrupt");

        let error = poll_ready(emit.as_mut()).expect_err("emit should be cancelled");
        assert_eq!(error.kind, VoiceErrorKind::Cancelled);
        assert_eq!(store.borrow().stats().release_count, 1);
        assert_eq!(store.borrow().stats().free_slots, 1);
        assert_eq!(reclaim_errors.get(), 0);
        assert!(matches!(
            receiver.try_recv(),
            Ok(DataFrame::TextDelta { text, .. }) if text == "occupy-capacity"
        ));
        assert_eq!(receiver.try_recv(), Err(TryRecvError::Empty));
    }

    #[test]
    fn processor_context_emits_control_without_blocking() {
        let (sender, receiver) = bounded_channel(1).expect("control channel");
        let mut ctx = ProcessorContext::with_ports(
            "node",
            Epoch::ZERO,
            CancellationSource::new().token(),
            ProcessorContextPorts::new().with_control_output(sender),
        );

        ctx.emit_control(ControlFrame::Drain {
            at: VoiceInstant::ZERO,
        })
        .expect("control emit should succeed");

        assert!(matches!(
            receiver.try_recv(),
            Ok(ControlFrame::Drain {
                at: VoiceInstant::ZERO
            })
        ));
    }

    #[test]
    fn processor_context_emits_events_to_scheduler_owned_sink() {
        let sink = ProcessorEventSink::new();
        let mut ctx = ProcessorContext::with_ports(
            "node",
            Epoch::ZERO,
            CancellationSource::new().token(),
            ProcessorContextPorts::new().with_event_sink(sink.clone()),
        );

        ctx.emit_event(VoiceEvent::SessionStateChanged {
            session_id: SessionId::from("session"),
            state: SessionLifecycleState::Running,
            at: VoiceInstant::ZERO,
        })
        .expect("event emit should succeed");

        let events = sink.snapshot();
        assert_eq!(events.len(), 1);
        assert!(matches!(
            events[0],
            VoiceEvent::SessionStateChanged {
                state: SessionLifecycleState::Running,
                ..
            }
        ));
    }

    #[test]
    fn missing_context_port_returns_internal_error() {
        let mut ctx = ProcessorContext::new("node", Epoch::ZERO);
        let mut emit = Box::pin(ctx.emit_data(text_frame("unrouted")));

        let error = poll_ready(emit.as_mut()).expect_err("missing port should fail");

        assert_eq!(error.kind, VoiceErrorKind::Internal);
    }

    #[derive(Debug)]
    struct LifecycleProcessor {
        id: NodeId,
        started: bool,
        stopped: bool,
    }

    #[async_trait::async_trait(?Send)]
    impl FrameProcessor for LifecycleProcessor {
        fn node_id(&self) -> &NodeId {
            &self.id
        }

        async fn on_start(&mut self, _ctx: &mut ProcessorContext) -> Result<(), VoiceError> {
            self.started = true;
            Ok(())
        }

        async fn on_stop(&mut self, _ctx: &mut ProcessorContext) -> Result<(), VoiceError> {
            self.stopped = true;
            Ok(())
        }
    }

    #[test]
    fn processor_lifecycle_callbacks_can_use_context() {
        let mut processor = LifecycleProcessor {
            id: NodeId::from("node"),
            started: false,
            stopped: false,
        };
        let mut ctx = ProcessorContext::new("node", Epoch::ZERO);

        poll_ready(Box::pin(processor.on_start(&mut ctx)).as_mut()).expect("start should succeed");
        poll_ready(Box::pin(processor.on_stop(&mut ctx)).as_mut()).expect("stop should succeed");

        assert!(processor.started);
        assert!(processor.stopped);
        assert_eq!(ctx.current_epoch(), Epoch::ZERO);
    }
}
