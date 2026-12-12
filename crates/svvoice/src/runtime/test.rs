use std::cell::RefCell;
use std::future::Future;
use std::pin::Pin;
use std::rc::Rc;
use std::task::{Context, Poll, Waker};

use crate::cancellation::CancellationToken;
use crate::error::VoiceError;
use crate::event::VoiceEvent;
use crate::frame::{ControlFrame, DataFrame};
use crate::ids::{Epoch, NodeId};
use crate::processor::{
    FrameProcessor, ProcessorCapabilities, ProcessorContext, ProcessorContextPorts,
    ProcessorEventSink,
};
use crate::scheduler::{Scheduler, SchedulerConfig};
use crate::time::{VoiceDuration, VoiceInstant};
use crate::topology::{EdgeRoute, EdgeSpec, NodeSpec, PipelineTopology};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TestRuntime;

impl TestRuntime {
    pub fn clock() -> TestClock {
        TestClock::default()
    }

    pub fn event_sink() -> TestEventSink {
        TestEventSink::default()
    }

    pub fn processor_context(node_id: impl Into<NodeId>, epoch: Epoch) -> ProcessorContext {
        ProcessorContext::new(node_id, epoch)
    }

    pub fn processor_context_with_ports(
        node_id: impl Into<NodeId>,
        epoch: Epoch,
        cancellation: CancellationToken,
        ports: ProcessorContextPorts,
    ) -> ProcessorContext {
        ProcessorContext::with_ports(node_id, epoch, cancellation, ports)
    }

    pub fn assert_log_contains(log: &Rc<RefCell<Vec<RecordedAction>>>, action: RecordedAction) {
        let borrowed = log.borrow();
        assert!(
            borrowed.contains(&action),
            "Expected action {:?} not found in log: {:?}",
            action,
            *borrowed
        );
    }

    pub fn assert_log_sequence(
        log: &Rc<RefCell<Vec<RecordedAction>>>,
        expected: &[RecordedAction],
    ) {
        let borrowed = log.borrow();
        let match_found = borrowed
            .windows(expected.len())
            .any(|window| window == expected);
        assert!(
            match_found,
            "Expected sequence {:?} not found in log: {:?}",
            expected, *borrowed
        );
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TestClock {
    now: VoiceInstant,
}

impl Default for TestClock {
    fn default() -> Self {
        Self {
            now: VoiceInstant::ZERO,
        }
    }
}

impl TestClock {
    pub fn now(&self) -> VoiceInstant {
        self.now
    }

    pub fn advance(&mut self, duration: VoiceDuration) -> VoiceInstant {
        self.now =
            VoiceInstant::from_micros(self.now.as_micros().saturating_add(duration.as_micros()));
        self.now
    }
}

#[derive(Debug, Default, Clone)]
pub struct TestEventSink {
    inner: ProcessorEventSink,
}

impl TestEventSink {
    pub fn push(&mut self, event: VoiceEvent) {
        self.inner.push(event);
    }

    pub fn processor_sink(&self) -> ProcessorEventSink {
        self.inner.clone()
    }

    pub fn events(&self) -> Vec<VoiceEvent> {
        self.inner.snapshot()
    }

    pub fn assert_contains_event(&self, predicate: impl Fn(&VoiceEvent) -> bool) {
        let events = self.events();
        assert!(
            events.iter().any(predicate),
            "Expected event not found in event sink logs: {:?}",
            events
        );
    }

    pub fn assert_no_event(&self, predicate: impl Fn(&VoiceEvent) -> bool) {
        let events = self.events();
        assert!(
            !events.iter().any(predicate),
            "Unexpected event found in event sink logs: {:?}",
            events
        );
    }

    pub fn assert_user_interrupted(&self, previous_epoch: Epoch, new_epoch: Epoch) {
        self.assert_contains_event(|event| {
            if let VoiceEvent::UserInterrupted {
                previous_epoch: prev,
                new_epoch: new,
                ..
            } = event
            {
                *prev == previous_epoch && *new == new_epoch
            } else {
                false
            }
        });
    }

    pub fn assert_session_state(&self, expected_state: crate::event::SessionLifecycleState) {
        self.assert_contains_event(|event| {
            if let VoiceEvent::SessionStateChanged { state, .. } = event {
                *state == expected_state
            } else {
                false
            }
        });
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum RecordedAction {
    Start(NodeId),
    Stop(NodeId),
    Control(NodeId, ControlFrame),
    Data(NodeId, DataFrame),
}

pub struct RecordingProcessor {
    id: NodeId,
    capabilities: ProcessorCapabilities,
    log: Rc<RefCell<Vec<RecordedAction>>>,
    forward_data: bool,
}

impl RecordingProcessor {
    pub fn new(id: impl Into<NodeId>, log: Rc<RefCell<Vec<RecordedAction>>>) -> Self {
        Self {
            id: id.into(),
            capabilities: ProcessorCapabilities::default(),
            log,
            forward_data: false,
        }
    }

    pub fn forwarder(id: impl Into<NodeId>, log: Rc<RefCell<Vec<RecordedAction>>>) -> Self {
        Self {
            id: id.into(),
            capabilities: ProcessorCapabilities::default(),
            log,
            forward_data: true,
        }
    }

    pub fn with_capabilities(mut self, caps: ProcessorCapabilities) -> Self {
        self.capabilities = caps;
        self
    }
}

#[async_trait::async_trait(?Send)]
impl FrameProcessor for RecordingProcessor {
    fn node_id(&self) -> &NodeId {
        &self.id
    }

    fn capabilities(&self) -> ProcessorCapabilities {
        self.capabilities
    }

    async fn on_start(&mut self, _ctx: &mut ProcessorContext) -> Result<(), VoiceError> {
        self.log
            .borrow_mut()
            .push(RecordedAction::Start(self.id.clone()));
        Ok(())
    }

    async fn on_control(
        &mut self,
        control: ControlFrame,
        _ctx: &mut ProcessorContext,
    ) -> Result<(), VoiceError> {
        self.log
            .borrow_mut()
            .push(RecordedAction::Control(self.id.clone(), control));
        Ok(())
    }

    async fn on_data(
        &mut self,
        data: DataFrame,
        ctx: &mut ProcessorContext,
    ) -> Result<(), VoiceError> {
        self.log
            .borrow_mut()
            .push(RecordedAction::Data(self.id.clone(), data.clone()));
        if self.forward_data {
            ctx.emit_data(data).await?;
        }
        Ok(())
    }

    async fn on_stop(&mut self, _ctx: &mut ProcessorContext) -> Result<(), VoiceError> {
        self.log
            .borrow_mut()
            .push(RecordedAction::Stop(self.id.clone()));
        Ok(())
    }
}

pub struct ScriptedProcessor {
    id: NodeId,
    capabilities: ProcessorCapabilities,
    log: Rc<RefCell<Vec<RecordedAction>>>,
    script: Box<dyn FnMut(&DataFrame) -> Vec<DataFrame>>,
}

impl ScriptedProcessor {
    pub fn new<F>(id: impl Into<NodeId>, log: Rc<RefCell<Vec<RecordedAction>>>, script: F) -> Self
    where
        F: FnMut(&DataFrame) -> Vec<DataFrame> + 'static,
    {
        Self {
            id: id.into(),
            capabilities: ProcessorCapabilities::default(),
            log,
            script: Box::new(script),
        }
    }

    pub fn with_capabilities(mut self, caps: ProcessorCapabilities) -> Self {
        self.capabilities = caps;
        self
    }
}

#[async_trait::async_trait(?Send)]
impl FrameProcessor for ScriptedProcessor {
    fn node_id(&self) -> &NodeId {
        &self.id
    }

    fn capabilities(&self) -> ProcessorCapabilities {
        self.capabilities
    }

    async fn on_start(&mut self, _ctx: &mut ProcessorContext) -> Result<(), VoiceError> {
        self.log
            .borrow_mut()
            .push(RecordedAction::Start(self.id.clone()));
        Ok(())
    }

    async fn on_control(
        &mut self,
        control: ControlFrame,
        _ctx: &mut ProcessorContext,
    ) -> Result<(), VoiceError> {
        self.log
            .borrow_mut()
            .push(RecordedAction::Control(self.id.clone(), control));
        Ok(())
    }

    async fn on_data(
        &mut self,
        data: DataFrame,
        ctx: &mut ProcessorContext,
    ) -> Result<(), VoiceError> {
        self.log
            .borrow_mut()
            .push(RecordedAction::Data(self.id.clone(), data.clone()));
        let outputs = (self.script)(&data);
        for out in outputs {
            ctx.emit_data(out).await?;
        }
        Ok(())
    }

    async fn on_stop(&mut self, _ctx: &mut ProcessorContext) -> Result<(), VoiceError> {
        self.log
            .borrow_mut()
            .push(RecordedAction::Stop(self.id.clone()));
        Ok(())
    }
}

pub struct BlockingProcessor {
    id: NodeId,
    capabilities: ProcessorCapabilities,
    log: Rc<RefCell<Vec<RecordedAction>>>,
    blocker: CancellationToken,
    forward_data: bool,
}

impl BlockingProcessor {
    pub fn new(
        id: impl Into<NodeId>,
        log: Rc<RefCell<Vec<RecordedAction>>>,
        blocker: CancellationToken,
    ) -> Self {
        Self {
            id: id.into(),
            capabilities: ProcessorCapabilities::default(),
            log,
            blocker,
            forward_data: false,
        }
    }

    pub fn forwarder(
        id: impl Into<NodeId>,
        log: Rc<RefCell<Vec<RecordedAction>>>,
        blocker: CancellationToken,
    ) -> Self {
        Self {
            id: id.into(),
            capabilities: ProcessorCapabilities::default(),
            log,
            blocker,
            forward_data: true,
        }
    }

    pub fn with_capabilities(mut self, caps: ProcessorCapabilities) -> Self {
        self.capabilities = caps;
        self
    }
}

struct SelectCancellation {
    token1: CancellationToken,
    token2: CancellationToken,
}

impl Future for SelectCancellation {
    type Output = ();

    fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Self::Output> {
        if self.token1.is_cancelled() || self.token2.is_cancelled() {
            Poll::Ready(())
        } else {
            self.token1.register_waker(cx.waker());
            self.token2.register_waker(cx.waker());
            Poll::Pending
        }
    }
}

#[async_trait::async_trait(?Send)]
impl FrameProcessor for BlockingProcessor {
    fn node_id(&self) -> &NodeId {
        &self.id
    }

    fn capabilities(&self) -> ProcessorCapabilities {
        self.capabilities
    }

    async fn on_start(&mut self, _ctx: &mut ProcessorContext) -> Result<(), VoiceError> {
        self.log
            .borrow_mut()
            .push(RecordedAction::Start(self.id.clone()));
        Ok(())
    }

    async fn on_control(
        &mut self,
        control: ControlFrame,
        _ctx: &mut ProcessorContext,
    ) -> Result<(), VoiceError> {
        self.log
            .borrow_mut()
            .push(RecordedAction::Control(self.id.clone(), control));
        Ok(())
    }

    async fn on_data(
        &mut self,
        data: DataFrame,
        ctx: &mut ProcessorContext,
    ) -> Result<(), VoiceError> {
        self.log
            .borrow_mut()
            .push(RecordedAction::Data(self.id.clone(), data.clone()));

        let ctx_cancel = ctx.cancellation();
        let select = SelectCancellation {
            token1: self.blocker.clone(),
            token2: ctx_cancel,
        };
        select.await;

        if self.forward_data {
            ctx.emit_data(data).await?;
        }
        Ok(())
    }

    async fn on_stop(&mut self, _ctx: &mut ProcessorContext) -> Result<(), VoiceError> {
        self.log
            .borrow_mut()
            .push(RecordedAction::Stop(self.id.clone()));
        Ok(())
    }
}

pub struct LinearPipelineFixture {
    pub scheduler: Scheduler,
    pub log: Rc<RefCell<Vec<RecordedAction>>>,
}

impl LinearPipelineFixture {
    pub fn new() -> Self {
        let log = Rc::new(RefCell::new(Vec::new()));
        let topology = PipelineTopology::new(
            vec![
                NodeSpec::new("input", "test"),
                NodeSpec::new("middle", "test"),
                NodeSpec::new("output", "test"),
            ],
            vec![
                EdgeSpec::new("input", "middle", 4, EdgeRoute::data()),
                EdgeSpec::new("middle", "output", 4, EdgeRoute::data()),
            ],
        )
        .expect("linear topology should validate");

        let processors: Vec<Box<dyn FrameProcessor>> = vec![
            Box::new(RecordingProcessor::forwarder("input", log.clone())),
            Box::new(RecordingProcessor::forwarder("middle", log.clone())),
            Box::new(RecordingProcessor::new("output", log.clone())),
        ];

        let scheduler = Scheduler::new(topology, processors, SchedulerConfig::default())
            .expect("scheduler should build");

        Self { scheduler, log }
    }
}

impl Default for LinearPipelineFixture {
    fn default() -> Self {
        Self::new()
    }
}

pub struct BlockedOutputFixture {
    pub scheduler: Scheduler,
    pub log: Rc<RefCell<Vec<RecordedAction>>>,
    pub blocker: crate::cancellation::CancellationSource,
}

impl BlockedOutputFixture {
    pub fn new() -> Self {
        let log = Rc::new(RefCell::new(Vec::new()));
        let topology = PipelineTopology::new(
            vec![
                NodeSpec::new("input", "test"),
                NodeSpec::new("middle", "test"),
                NodeSpec::new("output", "test"),
            ],
            vec![
                EdgeSpec::new("input", "middle", 1, EdgeRoute::data()),
                EdgeSpec::new("middle", "output", 1, EdgeRoute::data()),
            ],
        )
        .expect("topology should validate");

        let blocker = crate::cancellation::CancellationSource::new();

        let processors: Vec<Box<dyn FrameProcessor>> = vec![
            Box::new(RecordingProcessor::forwarder("input", log.clone())),
            Box::new(RecordingProcessor::forwarder("middle", log.clone())),
            Box::new(BlockingProcessor::new(
                "output",
                log.clone(),
                blocker.token(),
            )),
        ];

        let scheduler = Scheduler::new(topology, processors, SchedulerConfig::default())
            .expect("scheduler should build");

        Self {
            scheduler,
            log,
            blocker,
        }
    }
}

impl Default for BlockedOutputFixture {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::event::SessionLifecycleState;
    use crate::frame::FrameSource;
    use crate::ids::{FrameSeq, SessionId, TurnId};
    use crate::time::VoiceInstant;
    use std::sync::Arc;
    use std::task::Wake;

    #[derive(Debug)]
    struct CountWake;

    impl Wake for CountWake {
        fn wake(self: Arc<Self>) {}
        fn wake_by_ref(self: &Arc<Self>) {}
    }

    fn block_on_ready<F: Future>(future: F) -> F::Output {
        let waker = Waker::from(Arc::new(CountWake));
        let mut cx = Context::from_waker(&waker);
        let mut future = Box::pin(future);
        match Pin::new(&mut future).poll(&mut cx) {
            Poll::Ready(output) => output,
            Poll::Pending => panic!("test future unexpectedly pending"),
        }
    }

    fn text_frame(text: &str) -> DataFrame {
        DataFrame::TextDelta {
            role: crate::frame::TextRole::User,
            turn_id: TurnId::from("turn"),
            epoch: Epoch::ZERO,
            text: text.to_owned(),
            is_final: false,
            source: FrameSource {
                node_id: None,
                sequence: FrameSeq::new(0),
                emitted_at: VoiceInstant::ZERO,
            },
        }
    }

    #[test]
    fn test_clock_advances_without_wall_clock_sleep() {
        let mut clock = TestRuntime::clock();

        let now = clock.advance(VoiceDuration::from_millis(25));

        assert_eq!(now, VoiceInstant::from_micros(25_000));
        assert_eq!(clock.now(), VoiceInstant::from_micros(25_000));
    }

    #[test]
    fn test_event_sink_records_events_in_order() {
        let mut sink = TestRuntime::event_sink();

        sink.push(VoiceEvent::SessionStateChanged {
            session_id: SessionId::from("s"),
            state: SessionLifecycleState::Starting,
            at: VoiceInstant::ZERO,
        });
        sink.push(VoiceEvent::SessionStateChanged {
            session_id: SessionId::from("s"),
            state: SessionLifecycleState::Running,
            at: VoiceInstant::from_micros(1),
        });

        let events = sink.events();
        assert_eq!(events.len(), 2);

        sink.assert_session_state(SessionLifecycleState::Starting);
        sink.assert_session_state(SessionLifecycleState::Running);
        sink.assert_no_event(|event| matches!(event, VoiceEvent::Error { .. }));
    }

    #[test]
    fn test_linear_pipeline_fixture() {
        let mut fixture = LinearPipelineFixture::new();

        block_on_ready(fixture.scheduler.start()).expect("start should succeed");
        block_on_ready(
            fixture
                .scheduler
                .inject_data(&NodeId::from("input"), text_frame("hello")),
        )
        .expect("inject should succeed");
        block_on_ready(fixture.scheduler.run_until_idle()).expect("run should succeed");
        block_on_ready(fixture.scheduler.stop("done")).expect("stop should succeed");

        TestRuntime::assert_log_contains(
            &fixture.log,
            RecordedAction::Start(NodeId::from("input")),
        );
        TestRuntime::assert_log_contains(
            &fixture.log,
            RecordedAction::Data(NodeId::from("input"), text_frame("hello")),
        );
        TestRuntime::assert_log_contains(
            &fixture.log,
            RecordedAction::Data(NodeId::from("middle"), text_frame("hello")),
        );
        TestRuntime::assert_log_contains(
            &fixture.log,
            RecordedAction::Data(NodeId::from("output"), text_frame("hello")),
        );

        TestRuntime::assert_log_sequence(
            &fixture.log,
            &[
                RecordedAction::Start(NodeId::from("input")),
                RecordedAction::Start(NodeId::from("middle")),
                RecordedAction::Start(NodeId::from("output")),
            ],
        );
    }

    #[test]
    fn test_blocked_output_fixture() {
        let mut fixture = BlockedOutputFixture::new();

        block_on_ready(fixture.scheduler.start()).expect("start should succeed");

        // Inject first frame
        block_on_ready(
            fixture
                .scheduler
                .inject_data(&NodeId::from("input"), text_frame("first")),
        )
        .expect("inject should succeed");

        let waker = Waker::from(Arc::new(CountWake));
        let mut cx = Context::from_waker(&waker);

        // Run until idle. This will step input, step middle, and then step output which blocks on blocker.
        let mut run_future = Box::pin(fixture.scheduler.run_until_idle());
        assert!(Pin::new(&mut run_future).poll(&mut cx).is_pending());
        drop(run_future);

        // The first frame reached output, but output is blocked.
        // Verify input and middle have processed their steps.
        TestRuntime::assert_log_contains(
            &fixture.log,
            RecordedAction::Data(NodeId::from("input"), text_frame("first")),
        );
        TestRuntime::assert_log_contains(
            &fixture.log,
            RecordedAction::Data(NodeId::from("middle"), text_frame("first")),
        );
        TestRuntime::assert_log_contains(
            &fixture.log,
            RecordedAction::Data(NodeId::from("output"), text_frame("first")),
        );

        // Now cancel blocker to let output unblock
        fixture.blocker.cancel("test unblock");

        // The output processor is now unblocked. Running again will complete the idle pass.
        block_on_ready(fixture.scheduler.run_until_idle()).expect("run should succeed");

        // Inject second frame. Since blocker is already cancelled, this should complete cleanly.
        block_on_ready(
            fixture
                .scheduler
                .inject_data(&NodeId::from("input"), text_frame("second")),
        )
        .expect("inject should succeed");
        block_on_ready(fixture.scheduler.run_until_idle()).expect("run should succeed");

        // Middle should now have successfully emitted "second" to output
        TestRuntime::assert_log_contains(
            &fixture.log,
            RecordedAction::Data(NodeId::from("output"), text_frame("second")),
        );
    }

    #[test]
    fn test_scripted_processor() {
        let log = Rc::new(RefCell::new(Vec::new()));
        let script_log = log.clone();

        // Setup a scripted processor that maps text "ping" to text "pong"
        let proc = ScriptedProcessor::new("scripted", script_log, |data| {
            if let DataFrame::TextDelta {
                text,
                role,
                turn_id,
                epoch,
                is_final,
                source,
            } = data
            {
                if text == "ping" {
                    return vec![DataFrame::TextDelta {
                        text: "pong".to_owned(),
                        role: *role,
                        turn_id: turn_id.clone(),
                        epoch: *epoch,
                        is_final: *is_final,
                        source: source.clone(),
                    }];
                }
            }
            vec![]
        });

        assert_eq!(proc.node_id(), &NodeId::from("scripted"));
        assert_eq!(proc.capabilities(), ProcessorCapabilities::default());
    }
}
