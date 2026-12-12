use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, VecDeque};
use std::rc::Rc;

use serde::{Deserialize, Serialize};

use crate::buffer::{AudioBufferStats, AudioBufferStore};
use crate::cancellation::CancellationSource;
use crate::channel::{
    BoundedReceiver, BoundedSender, ProcessorInbox, TryRecvError, TrySendError, bounded_channel,
};
use crate::command::VoiceCommand;
use crate::config::ChannelCapacityConfig;
use crate::epoch::{EpochManager, EpochTransition};
use crate::error::{VoiceError, VoiceErrorKind};
use crate::event::VoiceEvent;
use crate::frame::{ControlFrame, DataFrame, SystemFrame};
use crate::ids::{BufferId, Epoch, NodeId};
use crate::processor::{
    DataFrameReclaimer, FrameProcessor, ProcessorContext, ProcessorContextPorts,
    ProcessorDataOutput, ProcessorEventSink, SharedAudioBufferStore,
};
use crate::time::VoiceInstant;
use crate::topology::{EdgeRoute, PipelineTopology};

pub struct Scheduler {
    topology: PipelineTopology,
    ordered_nodes: Vec<NodeId>,
    nodes: BTreeMap<NodeId, SchedulerNode>,
    control_senders: BTreeMap<NodeId, BoundedSender<ControlFrame>>,
    processor_control_receivers: Vec<(NodeId, BoundedReceiver<ControlFrame>)>,
    cancellation: CancellationSource,
    epoch_manager: EpochManager,
    current_epoch_cell: Rc<Cell<Epoch>>,
    audio_buffers: Option<SharedAudioBufferStore>,
    audio_reclaimer: Option<DataFrameReclaimer>,
    stale_assistant_audio_count: Rc<Cell<u64>>,
    dropped_audio_reclaim_error_count: Rc<Cell<u64>>,
    event_sink: ProcessorEventSink,
    system_frames: Vec<SystemFrame>,
    status: SchedulerStatus,
}

impl Scheduler {
    pub fn new(
        topology: PipelineTopology,
        processors: Vec<Box<dyn FrameProcessor>>,
        config: SchedulerConfig,
    ) -> Result<Self, VoiceError> {
        Self::new_inner(topology, processors, config, None)
    }

    pub fn with_audio_buffer_store<T>(
        topology: PipelineTopology,
        processors: Vec<Box<dyn FrameProcessor>>,
        config: SchedulerConfig,
        store: T,
    ) -> Result<Self, VoiceError>
    where
        T: AudioBufferStore + 'static,
    {
        Self::new_inner(
            topology,
            processors,
            config,
            Some(Rc::new(RefCell::new(
                Box::new(store) as Box<dyn AudioBufferStore>
            ))),
        )
    }

    fn new_inner(
        topology: PipelineTopology,
        processors: Vec<Box<dyn FrameProcessor>>,
        config: SchedulerConfig,
        audio_buffers: Option<SharedAudioBufferStore>,
    ) -> Result<Self, VoiceError> {
        topology.validate()?;
        reject_phase3_data_fanout(&topology)?;

        let ordered_nodes = topology.deterministic_node_order()?;
        let mut processor_map = processors_by_id(processors)?;
        let mut control_senders = BTreeMap::new();
        let mut control_receivers = BTreeMap::new();
        let mut processor_control_senders = BTreeMap::new();
        let mut processor_control_receivers = Vec::new();
        let mut inbound_edges = topology
            .nodes
            .iter()
            .map(|node| (node.id.clone(), Vec::new()))
            .collect::<BTreeMap<_, _>>();
        let mut data_outputs = BTreeMap::new();
        let event_sink = ProcessorEventSink::new();
        let cancellation = CancellationSource::new();
        let epoch_manager = EpochManager::new();
        let current_epoch_cell = Rc::new(Cell::new(epoch_manager.current()));
        let stale_assistant_audio_count = Rc::new(Cell::new(0));
        let dropped_audio_reclaim_error_count = Rc::new(Cell::new(0));
        let audio_reclaimer = audio_buffers.as_ref().map(|store| {
            DataFrameReclaimer::new(
                Rc::clone(store),
                Rc::clone(&dropped_audio_reclaim_error_count),
            )
        });

        for node in &topology.nodes {
            let (control_sender, control_receiver) =
                bounded_channel(config.capacities.control).map_err(channel_config_error)?;
            let (processor_control_sender, processor_control_receiver) =
                bounded_channel(config.capacities.control).map_err(channel_config_error)?;

            control_senders.insert(node.id.clone(), control_sender);
            control_receivers.insert(node.id.clone(), control_receiver);
            processor_control_senders.insert(node.id.clone(), processor_control_sender);
            processor_control_receivers.push((node.id.clone(), processor_control_receiver));
        }

        for edge in &topology.edges {
            let (sender, receiver) =
                bounded_channel(edge.capacity).map_err(channel_config_error)?;
            let gate_assistant_audio = edge.route == EdgeRoute::assistant_output();
            if data_outputs
                .insert(edge.from.clone(), (sender, gate_assistant_audio))
                .is_some()
            {
                return Err(config_error(format!(
                    "node '{}' has multiple outgoing data edges; Phase 3D requires an explicit bridge/merge processor",
                    edge.from
                )));
            }

            let Some(receivers) = inbound_edges.get_mut(&edge.to) else {
                return Err(config_error(format!(
                    "edge target node '{}' does not exist",
                    edge.to
                )));
            };
            receivers.push(receiver);
        }

        let mut nodes = BTreeMap::new();
        for node_id in &ordered_nodes {
            let Some(processor) = processor_map.remove(node_id) else {
                return Err(config_error(format!(
                    "missing processor for topology node '{}'",
                    node_id
                )));
            };

            let mut ports = ProcessorContextPorts::new()
                .with_event_sink(event_sink.clone())
                .with_control_output(
                    processor_control_senders
                        .remove(node_id)
                        .expect("processor control sender must exist for topology node"),
                );

            if let Some((data_sender, gate_assistant_audio)) = data_outputs.remove(node_id) {
                let mut output = ProcessorDataOutput::new(data_sender);
                if gate_assistant_audio {
                    output = output.with_epoch_gate(
                        Rc::clone(&current_epoch_cell),
                        Rc::clone(&stale_assistant_audio_count),
                    );
                }
                if let Some(reclaimer) = audio_reclaimer.as_ref() {
                    output = output.with_reclaimer(reclaimer.clone());
                }
                ports = ports.with_scheduler_data_output(output);
            }

            let context = ProcessorContext::with_ports(
                node_id.clone(),
                epoch_manager.current(),
                cancellation.token(),
                ports,
            );
            let inbox = ProcessorInbox::new(
                control_receivers
                    .remove(node_id)
                    .expect("control receiver must exist for topology node"),
                inbound_edges
                    .remove(node_id)
                    .expect("inbound receiver list must exist for topology node"),
            );
            nodes.insert(
                node_id.clone(),
                SchedulerNode {
                    processor,
                    context,
                    inbox,
                },
            );
        }

        if let Some(extra_id) = processor_map.keys().next() {
            return Err(config_error(format!(
                "processor '{}' is not present in topology",
                extra_id
            )));
        }

        Ok(Self {
            topology,
            ordered_nodes,
            nodes,
            control_senders,
            processor_control_receivers,
            cancellation,
            epoch_manager,
            current_epoch_cell,
            audio_buffers,
            audio_reclaimer,
            stale_assistant_audio_count,
            dropped_audio_reclaim_error_count,
            event_sink,
            system_frames: Vec::new(),
            status: SchedulerStatus::Idle,
        })
    }

    pub fn status(&self) -> SchedulerStatus {
        self.status
    }

    pub fn current_epoch(&self) -> Epoch {
        self.epoch_manager.current()
    }

    pub fn events(&self) -> Vec<VoiceEvent> {
        self.event_sink.snapshot()
    }

    pub fn stale_assistant_audio_count(&self) -> u64 {
        self.stale_assistant_audio_count.get()
    }

    pub fn dropped_audio_reclaim_error_count(&self) -> u64 {
        self.dropped_audio_reclaim_error_count.get()
    }

    pub fn audio_buffer_stats(&self) -> Option<AudioBufferStats> {
        self.audio_buffers
            .as_ref()
            .map(|store| store.borrow().stats())
    }

    pub fn system_frames(&self) -> &[SystemFrame] {
        &self.system_frames
    }

    pub fn snapshot(&self) -> SchedulerStateSnapshot {
        SchedulerStateSnapshot {
            status: self.status,
            current_epoch: self.current_epoch(),
            node_count: self.nodes.len(),
            edge_count: self.topology.edges.len(),
            event_count: self.event_sink.len(),
            system_frame_count: self.system_frames.len(),
            stale_assistant_audio_count: self.stale_assistant_audio_count(),
            dropped_audio_reclaim_error_count: self.dropped_audio_reclaim_error_count(),
        }
    }

    pub fn handle_command(&mut self, command: VoiceCommand) -> Result<(), VoiceError> {
        match command {
            VoiceCommand::Interrupt {
                turn_id,
                reason,
                at,
            } => {
                self.interrupt(turn_id, reason, at)?;
                Ok(())
            }
            other => Err(VoiceError::new(
                VoiceErrorKind::Internal,
                format!("scheduler command handling is not implemented for {other:?}"),
            )),
        }
    }

    pub fn interrupt(
        &mut self,
        turn_id: Option<crate::ids::TurnId>,
        reason: impl Into<String>,
        at: VoiceInstant,
    ) -> Result<EpochTransition, VoiceError> {
        let reason = reason.into();
        let transition = self.epoch_manager.interrupt()?;

        self.cancellation.cancel(reason.clone());
        self.cancellation = CancellationSource::new();
        self.refresh_runtime_contexts();

        self.event_sink.push(VoiceEvent::UserInterrupted {
            turn_id: turn_id.clone(),
            previous_epoch: transition.previous,
            new_epoch: transition.current,
            at,
        });
        self.broadcast_control(ControlFrame::Interrupt {
            turn_id,
            new_epoch: transition.current,
            at,
            reason,
        })?;

        Ok(transition)
    }

    pub async fn start(&mut self) -> Result<(), VoiceError> {
        if self.status == SchedulerStatus::Running {
            return Ok(());
        }

        self.status = SchedulerStatus::Starting;
        let order = self.ordered_nodes.clone();
        for node_id in order {
            let result = {
                let node = self
                    .nodes
                    .get_mut(&node_id)
                    .expect("ordered node must exist in scheduler");
                node.processor.on_start(&mut node.context).await
            };
            if let Err(error) = result {
                self.record_error(error.clone());
                return Err(error);
            }
            self.system_frames.push(SystemFrame::NodeStarted {
                node_id,
                at: VoiceInstant::ZERO,
            });
        }

        self.status = SchedulerStatus::Running;
        Ok(())
    }

    pub async fn stop(&mut self, reason: impl Into<String>) -> Result<(), VoiceError> {
        let reason = reason.into();
        self.status = SchedulerStatus::Stopping;

        let mut order = self.ordered_nodes.clone();
        order.reverse();
        for node_id in order {
            let result = {
                let node = self
                    .nodes
                    .get_mut(&node_id)
                    .expect("ordered node must exist in scheduler");
                node.processor.on_stop(&mut node.context).await
            };
            if let Err(error) = result {
                self.record_error(error.clone());
                return Err(error);
            }
            self.system_frames.push(SystemFrame::NodeStopped {
                node_id,
                at: VoiceInstant::ZERO,
                reason: reason.clone(),
            });
        }

        self.status = SchedulerStatus::Stopped;
        Ok(())
    }

    pub async fn shutdown(
        &mut self,
        at: VoiceInstant,
        reason: impl Into<String>,
    ) -> Result<(), VoiceError> {
        let reason = reason.into();
        self.cancellation.cancel(reason.clone());
        if let Err(error) = self.drain_queued_data() {
            self.record_error(error.clone());
            return Err(error);
        }
        self.broadcast_control(ControlFrame::Shutdown {
            at,
            reason: reason.clone(),
        })?;
        self.run_until_idle().await?;
        self.stop(reason).await
    }

    pub async fn inject_data(
        &mut self,
        node_id: &NodeId,
        data: DataFrame,
    ) -> Result<(), VoiceError> {
        let result = {
            let Some(node) = self.nodes.get_mut(node_id) else {
                return Err(config_error(format!(
                    "cannot inject data into unknown node '{}'",
                    node_id
                )));
            };
            node.processor.on_data(data, &mut node.context).await
        };

        self.handle_processor_result(result)?;
        self.drain_processor_controls()?;
        Ok(())
    }

    pub async fn run_until_idle(&mut self) -> Result<usize, VoiceError> {
        let mut processed = 0usize;

        loop {
            let mut progressed = self.drain_processor_controls()?;
            let order = self.ordered_nodes.clone();
            for node_id in order {
                if self.step_node(&node_id).await? {
                    processed += 1;
                    progressed = true;
                    if self.drain_processor_controls()? {
                        progressed = true;
                    }
                }
            }

            if !progressed {
                break;
            }
        }

        Ok(processed)
    }

    pub fn broadcast_control(&mut self, control: ControlFrame) -> Result<(), VoiceError> {
        for sender in self.control_senders.values() {
            sender
                .try_send_with_coalescing(control.clone(), coalesce_control_queue)
                .map_err(map_control_enqueue_error)?;
        }
        Ok(())
    }

    async fn step_node(&mut self, node_id: &NodeId) -> Result<bool, VoiceError> {
        let Some(frame) = self
            .nodes
            .get(node_id)
            .expect("node must exist")
            .inbox
            .try_recv_priority()
            .ok()
        else {
            return Ok(false);
        };

        let result = match frame {
            crate::channel::ProcessorInboxFrame::Control(control) => {
                let node = self
                    .nodes
                    .get_mut(node_id)
                    .expect("node must exist after inbox poll");
                node.processor.on_control(control, &mut node.context).await
            }
            crate::channel::ProcessorInboxFrame::Data { data, .. } => {
                if self.should_drop_stale_assistant_audio(&data) {
                    if let Err(error) = self.drop_owned_data_frame(&data) {
                        self.record_error(error.clone());
                        return Err(error);
                    }
                    return Ok(true);
                }

                let node = self
                    .nodes
                    .get_mut(node_id)
                    .expect("node must exist after inbox poll");
                node.processor.on_data(data, &mut node.context).await
            }
        };

        self.handle_processor_result(result)?;

        Ok(true)
    }

    fn drain_processor_controls(&mut self) -> Result<bool, VoiceError> {
        let mut controls = Vec::new();
        for (_node_id, receiver) in &self.processor_control_receivers {
            loop {
                match receiver.try_recv() {
                    Ok(control) => controls.push(control),
                    Err(TryRecvError::Empty | TryRecvError::Closed) => break,
                }
            }
        }

        let progressed = !controls.is_empty();
        for control in controls {
            self.broadcast_control(control)?;
        }
        Ok(progressed)
    }

    fn refresh_runtime_contexts(&mut self) {
        let current_epoch = self.epoch_manager.current();
        self.current_epoch_cell.set(current_epoch);
        let cancellation = self.cancellation.token();
        for node in self.nodes.values_mut() {
            node.context.set_current_epoch(current_epoch);
            node.context.set_cancellation(cancellation.clone());
        }
    }

    fn handle_processor_result(
        &mut self,
        result: Result<(), VoiceError>,
    ) -> Result<(), VoiceError> {
        match result {
            Ok(()) => Ok(()),
            Err(error) if error.kind == VoiceErrorKind::Cancelled => Ok(()),
            Err(error) => {
                self.record_error(error.clone());
                Err(error)
            }
        }
    }

    fn should_drop_stale_assistant_audio(&self, data: &DataFrame) -> bool {
        matches!(
            data,
            DataFrame::AssistantAudio { audio, .. }
                if !self.epoch_manager.is_current(audio.epoch)
        )
    }

    fn drop_owned_data_frame(&self, data: &DataFrame) -> Result<(), VoiceError> {
        if self.should_drop_stale_assistant_audio(data) {
            self.stale_assistant_audio_count
                .set(self.stale_assistant_audio_count.get().saturating_add(1));
        }
        self.release_owned_data_frame(data)
    }

    fn release_owned_data_frame(&self, data: &DataFrame) -> Result<(), VoiceError> {
        if data_audio_buffer(data).is_none() {
            return Ok(());
        }

        let Some(reclaimer) = self.audio_reclaimer.as_ref() else {
            self.dropped_audio_reclaim_error_count.set(
                self.dropped_audio_reclaim_error_count
                    .get()
                    .saturating_add(1),
            );
            return Err(VoiceError::new(
                VoiceErrorKind::Internal,
                "scheduler dropped an owned audio frame without an audio buffer store",
            ));
        };

        reclaimer.release_data_frame(data)
    }

    fn drain_queued_data(&self) -> Result<usize, VoiceError> {
        let mut drained_count = 0usize;
        for node in self.nodes.values() {
            for data in node.inbox.drain_data() {
                self.release_owned_data_frame(&data)?;
                drained_count = drained_count.saturating_add(1);
            }
        }
        Ok(drained_count)
    }

    fn record_error(&mut self, error: VoiceError) {
        self.status = SchedulerStatus::Failed;
        self.system_frames.push(SystemFrame::Error {
            error: error.clone(),
            at: VoiceInstant::ZERO,
        });
        self.event_sink.push(VoiceEvent::Error {
            error,
            at: VoiceInstant::ZERO,
        });
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SchedulerConfig {
    pub capacities: ChannelCapacityConfig,
}

impl Default for SchedulerConfig {
    fn default() -> Self {
        Self {
            capacities: ChannelCapacityConfig::default(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum SchedulerStatus {
    Idle,
    Starting,
    Running,
    Stopping,
    Stopped,
    Failed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct SchedulerStateSnapshot {
    pub status: SchedulerStatus,
    pub current_epoch: Epoch,
    pub node_count: usize,
    pub edge_count: usize,
    pub event_count: usize,
    pub system_frame_count: usize,
    pub stale_assistant_audio_count: u64,
    pub dropped_audio_reclaim_error_count: u64,
}

struct SchedulerNode {
    processor: Box<dyn FrameProcessor>,
    context: ProcessorContext,
    inbox: ProcessorInbox,
}

fn processors_by_id(
    processors: Vec<Box<dyn FrameProcessor>>,
) -> Result<BTreeMap<NodeId, Box<dyn FrameProcessor>>, VoiceError> {
    let mut map = BTreeMap::new();
    for processor in processors {
        let id = processor.node_id().clone();
        if map.insert(id.clone(), processor).is_some() {
            return Err(config_error(format!(
                "duplicate processor for topology node '{}'",
                id
            )));
        }
    }
    Ok(map)
}

fn reject_phase3_data_fanout(topology: &PipelineTopology) -> Result<(), VoiceError> {
    let mut outgoing = BTreeMap::<NodeId, usize>::new();
    for edge in &topology.edges {
        let count = outgoing.entry(edge.from.clone()).or_default();
        *count += 1;
        if *count > 1 {
            return Err(config_error(format!(
                "node '{}' has multiple outgoing data edges; Phase 3D requires an explicit bridge/merge processor",
                edge.from
            )));
        }
    }
    Ok(())
}

fn coalesce_control_queue(queue: &mut VecDeque<ControlFrame>, incoming: &ControlFrame) {
    if matches!(incoming, ControlFrame::Shutdown { .. }) {
        queue.clear();
        return;
    }

    queue.retain(|queued| !should_coalesce_control(queued, incoming));
}

fn should_coalesce_control(queued: &ControlFrame, incoming: &ControlFrame) -> bool {
    match (queued, incoming) {
        (
            ControlFrame::Interrupt {
                new_epoch: queued_epoch,
                ..
            },
            ControlFrame::Interrupt {
                new_epoch: incoming_epoch,
                ..
            },
        ) => queued_epoch <= incoming_epoch,
        (
            ControlFrame::CancelTurn {
                turn_id: queued_turn,
                new_epoch: queued_epoch,
                ..
            },
            ControlFrame::CancelTurn {
                turn_id: incoming_turn,
                new_epoch: incoming_epoch,
                ..
            },
        ) => queued_turn == incoming_turn && queued_epoch <= incoming_epoch,
        (
            ControlFrame::Flush {
                epoch: queued_epoch,
                ..
            },
            ControlFrame::Flush {
                epoch: incoming_epoch,
                ..
            },
        ) => queued_epoch == incoming_epoch,
        _ => false,
    }
}

fn map_control_enqueue_error(error: TrySendError<ControlFrame>) -> VoiceError {
    match error {
        TrySendError::Closed(_) => VoiceError::new(
            VoiceErrorKind::ChannelClosed,
            "scheduler control queue is closed",
        ),
        TrySendError::Full(_) => VoiceError::new(
            VoiceErrorKind::Internal,
            "scheduler control queue is full after same-type coalescing",
        ),
    }
}

fn channel_config_error(error: VoiceError) -> VoiceError {
    VoiceError::new(
        error.kind,
        format!("scheduler channel setup failed: {}", error.message),
    )
}

fn config_error(message: impl Into<String>) -> VoiceError {
    VoiceError::new(VoiceErrorKind::Config, message)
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::audio::{AudioFormat, AudioFrameRef, AudioFrameShape, AudioSource, SampleRange};
    use crate::buffer::{AudioBufferStore, MemoryAudioBufferStore};
    use crate::command::VoiceCommand;
    use crate::event::VoiceEvent;
    use crate::frame::{FrameSource, TextRole};
    use crate::ids::{FrameSeq, TurnId};
    use crate::topology::{EdgeRoute, EdgeSpec, NodeSpec};
    use std::cell::RefCell;
    use std::future::Future;
    use std::pin::Pin;
    use std::rc::Rc;
    use std::sync::Arc;
    use std::task::{Context, Poll, Wake, Waker};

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
            Poll::Pending => panic!("scheduler test future unexpectedly pending"),
        }
    }

    #[derive(Debug, Clone, PartialEq)]
    enum Recorded {
        Start(String),
        Stop(String),
        Control(String),
        Data(String),
    }

    type Log = Rc<RefCell<Vec<Recorded>>>;

    struct RecordingProcessor {
        id: NodeId,
        log: Log,
        forward_data: bool,
    }

    impl RecordingProcessor {
        fn new(id: &str, log: Log) -> Self {
            Self {
                id: NodeId::from(id),
                log,
                forward_data: false,
            }
        }

        fn forwarder(id: &str, log: Log) -> Self {
            Self {
                id: NodeId::from(id),
                log,
                forward_data: true,
            }
        }
    }

    #[async_trait::async_trait(?Send)]
    impl FrameProcessor for RecordingProcessor {
        fn node_id(&self) -> &NodeId {
            &self.id
        }

        async fn on_start(&mut self, _ctx: &mut ProcessorContext) -> Result<(), VoiceError> {
            self.log
                .borrow_mut()
                .push(Recorded::Start(self.id.to_string()));
            Ok(())
        }

        async fn on_control(
            &mut self,
            control: ControlFrame,
            _ctx: &mut ProcessorContext,
        ) -> Result<(), VoiceError> {
            self.log.borrow_mut().push(Recorded::Control(format!(
                "{}:{}",
                self.id,
                control_label(&control)
            )));
            Ok(())
        }

        async fn on_data(
            &mut self,
            data: DataFrame,
            ctx: &mut ProcessorContext,
        ) -> Result<(), VoiceError> {
            match &data {
                DataFrame::TextDelta { text, .. } => {
                    self.log
                        .borrow_mut()
                        .push(Recorded::Data(format!("{}:{text}", self.id)));
                }
                DataFrame::AssistantAudio { audio, .. } => {
                    self.log.borrow_mut().push(Recorded::Data(format!(
                        "{}:assistant_audio:{}",
                        self.id,
                        audio.epoch.get()
                    )));
                }
                DataFrame::UserAudio { audio, .. } => {
                    self.log.borrow_mut().push(Recorded::Data(format!(
                        "{}:user_audio:{}",
                        self.id,
                        audio.epoch.get()
                    )));
                }
                DataFrame::AssistantAudioEnd { epoch, .. } => {
                    self.log.borrow_mut().push(Recorded::Data(format!(
                        "{}:assistant_audio_end:{}",
                        self.id,
                        epoch.get()
                    )));
                }
                DataFrame::ToolCall { .. } | DataFrame::ToolResult { .. } => {}
            }

            if self.forward_data {
                ctx.emit_data(data).await?;
            }

            Ok(())
        }

        async fn on_stop(&mut self, _ctx: &mut ProcessorContext) -> Result<(), VoiceError> {
            self.log
                .borrow_mut()
                .push(Recorded::Stop(self.id.to_string()));
            Ok(())
        }
    }

    struct ErrorProcessor {
        id: NodeId,
    }

    #[async_trait::async_trait(?Send)]
    impl FrameProcessor for ErrorProcessor {
        fn node_id(&self) -> &NodeId {
            &self.id
        }

        async fn on_data(
            &mut self,
            _data: DataFrame,
            _ctx: &mut ProcessorContext,
        ) -> Result<(), VoiceError> {
            Err(VoiceError::new(
                VoiceErrorKind::Internal,
                "processor failed",
            ))
        }
    }

    fn topology(nodes: &[&str], edges: &[(&str, &str)]) -> PipelineTopology {
        PipelineTopology::new(
            nodes.iter().map(|id| NodeSpec::new(*id, "test")).collect(),
            edges
                .iter()
                .map(|(from, to)| EdgeSpec::new(*from, *to, 4, EdgeRoute::data()))
                .collect(),
        )
        .expect("topology should validate")
    }

    fn topology_with_route(
        nodes: &[&str],
        from: &str,
        to: &str,
        route: EdgeRoute,
    ) -> PipelineTopology {
        PipelineTopology::new(
            nodes.iter().map(|id| NodeSpec::new(*id, "test")).collect(),
            vec![EdgeSpec::new(from, to, 4, route)],
        )
        .expect("topology should validate")
    }

    fn scheduler(
        topology: PipelineTopology,
        processors: Vec<Box<dyn FrameProcessor>>,
    ) -> Scheduler {
        Scheduler::new(topology, processors, SchedulerConfig::default())
            .expect("scheduler should build")
    }

    fn text_frame(text: &str) -> DataFrame {
        DataFrame::TextDelta {
            role: TextRole::User,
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

    fn audio_frame(buffer: BufferId, epoch: Epoch, assistant: bool) -> DataFrame {
        let audio = AudioFrameRef::new(
            buffer,
            SampleRange::full(16),
            AudioFormat::F32Mono16k,
            epoch,
            VoiceInstant::ZERO,
            if assistant {
                AudioSource::Synthesizer
            } else {
                AudioSource::Microphone
            },
        );
        let source = FrameSource {
            node_id: None,
            sequence: FrameSeq::new(0),
            emitted_at: VoiceInstant::ZERO,
        };

        if assistant {
            DataFrame::AssistantAudio { audio, source }
        } else {
            DataFrame::UserAudio { audio, source }
        }
    }

    fn audio_store_with_one_buffer() -> (MemoryAudioBufferStore, BufferId) {
        let mut store = MemoryAudioBufferStore::new();
        let buffer = store
            .acquire(AudioFrameShape::new(AudioFormat::F32Mono16k, 16))
            .expect("buffer acquire should succeed");
        (store, buffer)
    }

    fn audio_store_with_buffers(count: usize) -> (MemoryAudioBufferStore, Vec<BufferId>) {
        let mut store = MemoryAudioBufferStore::new();
        let mut buffers = Vec::new();
        for _ in 0..count {
            buffers.push(
                store
                    .acquire(AudioFrameShape::new(AudioFormat::F32Mono16k, 16))
                    .expect("buffer acquire should succeed"),
            );
        }
        (store, buffers)
    }

    fn control_label(control: &ControlFrame) -> &'static str {
        match control {
            ControlFrame::Interrupt { .. } => "interrupt",
            ControlFrame::Flush { .. } => "flush",
            ControlFrame::CancelTurn { .. } => "cancel_turn",
            ControlFrame::Drain { .. } => "drain",
            ControlFrame::Shutdown { .. } => "shutdown",
            ControlFrame::BeginTurn { .. } => "begin_turn",
            ControlFrame::EndTurn { .. } => "end_turn",
            ControlFrame::TurnSignal { .. } => "turn_signal",
            ControlFrame::UserSpeechStarted { .. } => "speech_started",
            ControlFrame::UserSpeechStopped { .. } => "speech_stopped",
            ControlFrame::FlushStt { .. } => "flush_stt",
            ControlFrame::AssistantOutputStarted { .. } => "assistant_output_started",
            ControlFrame::AssistantOutputEnded { .. } => "assistant_output_ended",
            ControlFrame::SubmitToolResult { .. } => "submit_tool_result",
        }
    }

    #[test]
    fn scheduler_rejects_missing_processor() {
        let error = match Scheduler::new(
            topology(&["a"], &[]),
            Vec::new(),
            SchedulerConfig::default(),
        ) {
            Ok(_) => panic!("missing processor should fail"),
            Err(error) => error,
        };

        assert_eq!(error.kind, VoiceErrorKind::Config);
        assert!(error.message.contains("missing processor"));
    }

    #[test]
    fn scheduler_rejects_phase3_data_fanout() {
        let log = Rc::new(RefCell::new(Vec::new()));
        let error = match Scheduler::new(
            topology(&["a", "b", "c"], &[("a", "b"), ("a", "c")]),
            vec![
                Box::new(RecordingProcessor::new("a", log.clone())),
                Box::new(RecordingProcessor::new("b", log.clone())),
                Box::new(RecordingProcessor::new("c", log)),
            ],
            SchedulerConfig::default(),
        ) {
            Ok(_) => panic!("fanout should fail"),
            Err(error) => error,
        };

        assert_eq!(error.kind, VoiceErrorKind::Config);
        assert!(error.message.contains("multiple outgoing"));
    }

    #[test]
    fn start_and_stop_use_deterministic_order() {
        let log = Rc::new(RefCell::new(Vec::new()));
        let mut scheduler = scheduler(
            topology(&["b", "a", "merge"], &[("b", "merge"), ("a", "merge")]),
            vec![
                Box::new(RecordingProcessor::new("b", log.clone())),
                Box::new(RecordingProcessor::new("a", log.clone())),
                Box::new(RecordingProcessor::new("merge", log.clone())),
            ],
        );

        block_on_ready(scheduler.start()).expect("start should succeed");
        block_on_ready(scheduler.stop("done")).expect("stop should succeed");

        assert_eq!(
            &*log.borrow(),
            &[
                Recorded::Start("b".to_owned()),
                Recorded::Start("a".to_owned()),
                Recorded::Start("merge".to_owned()),
                Recorded::Stop("merge".to_owned()),
                Recorded::Stop("a".to_owned()),
                Recorded::Stop("b".to_owned()),
            ]
        );
    }

    #[test]
    fn data_flows_through_two_processors() {
        let log = Rc::new(RefCell::new(Vec::new()));
        let mut scheduler = scheduler(
            topology(&["input", "output"], &[("input", "output")]),
            vec![
                Box::new(RecordingProcessor::forwarder("input", log.clone())),
                Box::new(RecordingProcessor::new("output", log.clone())),
            ],
        );

        block_on_ready(scheduler.start()).expect("start should succeed");
        block_on_ready(scheduler.inject_data(&NodeId::from("input"), text_frame("hello")))
            .expect("inject should succeed");
        block_on_ready(scheduler.run_until_idle()).expect("run should succeed");

        assert!(
            log.borrow()
                .contains(&Recorded::Data("input:hello".to_owned()))
        );
        assert!(
            log.borrow()
                .contains(&Recorded::Data("output:hello".to_owned()))
        );
    }

    #[test]
    fn fan_in_is_delivered_through_separate_queues_in_declared_order() {
        let log = Rc::new(RefCell::new(Vec::new()));
        let mut scheduler = scheduler(
            topology(&["a", "b", "merge"], &[("a", "merge"), ("b", "merge")]),
            vec![
                Box::new(RecordingProcessor::forwarder("a", log.clone())),
                Box::new(RecordingProcessor::forwarder("b", log.clone())),
                Box::new(RecordingProcessor::new("merge", log.clone())),
            ],
        );

        block_on_ready(scheduler.start()).expect("start should succeed");
        block_on_ready(scheduler.inject_data(&NodeId::from("b"), text_frame("from-b")))
            .expect("inject b");
        block_on_ready(scheduler.inject_data(&NodeId::from("a"), text_frame("from-a")))
            .expect("inject a");
        block_on_ready(scheduler.run_until_idle()).expect("run should succeed");

        let log = log.borrow();
        let merge_a = log
            .iter()
            .position(|entry| entry == &Recorded::Data("merge:from-a".to_owned()))
            .expect("merge should receive from a");
        let merge_b = log
            .iter()
            .position(|entry| entry == &Recorded::Data("merge:from-b".to_owned()))
            .expect("merge should receive from b");
        assert!(merge_a < merge_b);
    }

    #[test]
    fn control_frame_outranks_already_queued_data() {
        let log = Rc::new(RefCell::new(Vec::new()));
        let mut scheduler = scheduler(
            topology(&["source", "target"], &[("source", "target")]),
            vec![
                Box::new(RecordingProcessor::forwarder("source", log.clone())),
                Box::new(RecordingProcessor::new("target", log.clone())),
            ],
        );

        block_on_ready(scheduler.start()).expect("start should succeed");
        block_on_ready(scheduler.inject_data(&NodeId::from("source"), text_frame("queued")))
            .expect("inject should succeed");
        scheduler
            .broadcast_control(ControlFrame::Drain {
                at: VoiceInstant::ZERO,
            })
            .expect("broadcast should succeed");
        block_on_ready(scheduler.run_until_idle()).expect("run should succeed");

        let log = log.borrow();
        let control = log
            .iter()
            .position(|entry| entry == &Recorded::Control("target:drain".to_owned()))
            .expect("target should receive drain");
        let data = log
            .iter()
            .position(|entry| entry == &Recorded::Data("target:queued".to_owned()))
            .expect("target should receive data");
        assert!(control < data);
    }

    #[test]
    fn same_type_interrupt_coalescing_keeps_newest_epoch() {
        let log = Rc::new(RefCell::new(Vec::new()));
        let mut config = SchedulerConfig::default();
        config.capacities.control = 1;
        let mut scheduler = Scheduler::new(
            topology(&["node"], &[]),
            vec![Box::new(RecordingProcessor::new("node", log.clone()))],
            config,
        )
        .expect("scheduler should build");

        scheduler
            .broadcast_control(ControlFrame::Interrupt {
                turn_id: None,
                new_epoch: Epoch::new(1),
                at: VoiceInstant::ZERO,
                reason: "old".to_owned(),
            })
            .expect("old interrupt should enqueue");
        scheduler
            .broadcast_control(ControlFrame::Interrupt {
                turn_id: None,
                new_epoch: Epoch::new(2),
                at: VoiceInstant::ZERO,
                reason: "new".to_owned(),
            })
            .expect("new interrupt should coalesce old");
        block_on_ready(scheduler.run_until_idle()).expect("run should succeed");

        assert_eq!(
            &*log.borrow(),
            &[Recorded::Control("node:interrupt".to_owned())]
        );
    }

    #[test]
    fn queued_flush_survives_incoming_interrupt() {
        let log = Rc::new(RefCell::new(Vec::new()));
        let mut config = SchedulerConfig::default();
        config.capacities.control = 2;
        let mut scheduler = Scheduler::new(
            topology(&["node"], &[]),
            vec![Box::new(RecordingProcessor::new("node", log.clone()))],
            config,
        )
        .expect("scheduler should build");

        scheduler
            .broadcast_control(ControlFrame::Flush {
                epoch: Epoch::new(1),
                at: VoiceInstant::ZERO,
                reason: "flush".to_owned(),
            })
            .expect("flush should enqueue");
        scheduler
            .broadcast_control(ControlFrame::Interrupt {
                turn_id: None,
                new_epoch: Epoch::new(2),
                at: VoiceInstant::ZERO,
                reason: "interrupt".to_owned(),
            })
            .expect("interrupt should enqueue without erasing flush");
        block_on_ready(scheduler.run_until_idle()).expect("run should succeed");

        assert_eq!(
            &*log.borrow(),
            &[
                Recorded::Control("node:flush".to_owned()),
                Recorded::Control("node:interrupt".to_owned()),
            ]
        );
    }

    #[test]
    fn interrupt_broadcast_reaches_every_processor() {
        let log = Rc::new(RefCell::new(Vec::new()));
        let mut scheduler = scheduler(
            topology(&["a", "b"], &[]),
            vec![
                Box::new(RecordingProcessor::new("a", log.clone())),
                Box::new(RecordingProcessor::new("b", log.clone())),
            ],
        );

        scheduler
            .broadcast_control(ControlFrame::Interrupt {
                turn_id: None,
                new_epoch: Epoch::new(1),
                at: VoiceInstant::ZERO,
                reason: "interrupt".to_owned(),
            })
            .expect("broadcast should succeed");
        block_on_ready(scheduler.run_until_idle()).expect("run should succeed");

        assert!(
            log.borrow()
                .contains(&Recorded::Control("a:interrupt".to_owned()))
        );
        assert!(
            log.borrow()
                .contains(&Recorded::Control("b:interrupt".to_owned()))
        );
    }

    #[test]
    fn interrupt_command_increments_epoch_emits_event_and_broadcasts_control() {
        let log = Rc::new(RefCell::new(Vec::new()));
        let mut scheduler = scheduler(
            topology(&["a", "b"], &[]),
            vec![
                Box::new(RecordingProcessor::new("a", log.clone())),
                Box::new(RecordingProcessor::new("b", log.clone())),
            ],
        );

        scheduler
            .handle_command(VoiceCommand::Interrupt {
                turn_id: Some(TurnId::from("turn")),
                reason: "barge-in".to_owned(),
                at: VoiceInstant::ZERO,
            })
            .expect("interrupt command should succeed");
        block_on_ready(scheduler.run_until_idle()).expect("run should succeed");

        assert_eq!(scheduler.current_epoch(), Epoch::new(1));
        assert!(matches!(
            scheduler.events().last(),
            Some(VoiceEvent::UserInterrupted {
                previous_epoch: Epoch::ZERO,
                new_epoch,
                ..
            }) if *new_epoch == Epoch::new(1)
        ));
        assert!(
            log.borrow()
                .contains(&Recorded::Control("a:interrupt".to_owned()))
        );
        assert!(
            log.borrow()
                .contains(&Recorded::Control("b:interrupt".to_owned()))
        );
    }

    #[test]
    fn stale_assistant_audio_is_dropped_and_buffer_is_released() {
        let log = Rc::new(RefCell::new(Vec::new()));
        let (store, buffer) = audio_store_with_one_buffer();
        let mut scheduler = Scheduler::with_audio_buffer_store(
            topology_with_route(
                &["tts", "playback"],
                "tts",
                "playback",
                EdgeRoute::assistant_output(),
            ),
            vec![
                Box::new(RecordingProcessor::forwarder("tts", log.clone())),
                Box::new(RecordingProcessor::new("playback", log.clone())),
            ],
            SchedulerConfig::default(),
            store,
        )
        .expect("scheduler should build");

        scheduler
            .interrupt(None, "barge-in", VoiceInstant::ZERO)
            .expect("interrupt should advance epoch");
        block_on_ready(
            scheduler.inject_data(&NodeId::from("tts"), audio_frame(buffer, Epoch::ZERO, true)),
        )
        .expect("stale audio should be dropped without failing");
        block_on_ready(scheduler.run_until_idle()).expect("run should succeed");

        assert!(
            !log.borrow()
                .contains(&Recorded::Data("playback:assistant_audio:0".to_owned()))
        );
        assert_eq!(scheduler.stale_assistant_audio_count(), 1);
        let stats = scheduler
            .audio_buffer_stats()
            .expect("scheduler should expose store stats");
        assert_eq!(stats.release_count, 1);
        assert_eq!(stats.free_slots, 1);
    }

    #[test]
    fn queued_assistant_audio_from_old_epoch_is_dropped_after_interrupt() {
        let log = Rc::new(RefCell::new(Vec::new()));
        let (store, buffer) = audio_store_with_one_buffer();
        let mut scheduler = Scheduler::with_audio_buffer_store(
            topology_with_route(
                &["tts", "playback"],
                "tts",
                "playback",
                EdgeRoute::assistant_output(),
            ),
            vec![
                Box::new(RecordingProcessor::forwarder("tts", log.clone())),
                Box::new(RecordingProcessor::new("playback", log.clone())),
            ],
            SchedulerConfig::default(),
            store,
        )
        .expect("scheduler should build");

        block_on_ready(
            scheduler.inject_data(&NodeId::from("tts"), audio_frame(buffer, Epoch::ZERO, true)),
        )
        .expect("audio should enqueue before interrupt");
        scheduler
            .interrupt(None, "barge-in", VoiceInstant::ZERO)
            .expect("interrupt should advance epoch");
        block_on_ready(scheduler.run_until_idle()).expect("run should succeed");

        assert!(
            !log.borrow()
                .contains(&Recorded::Data("playback:assistant_audio:0".to_owned()))
        );
        assert_eq!(scheduler.stale_assistant_audio_count(), 1);
        let stats = scheduler
            .audio_buffer_stats()
            .expect("scheduler should expose store stats");
        assert_eq!(stats.release_count, 1);
        assert_eq!(stats.free_slots, 1);
    }

    #[test]
    fn repeated_interrupt_drop_cycles_return_buffers_to_free_list() {
        let log = Rc::new(RefCell::new(Vec::new()));
        let (store, buffers) = audio_store_with_buffers(3);
        let mut scheduler = Scheduler::with_audio_buffer_store(
            topology_with_route(
                &["tts", "playback"],
                "tts",
                "playback",
                EdgeRoute::assistant_output(),
            ),
            vec![
                Box::new(RecordingProcessor::forwarder("tts", log.clone())),
                Box::new(RecordingProcessor::new("playback", log.clone())),
            ],
            SchedulerConfig::default(),
            store,
        )
        .expect("scheduler should build");

        for (index, buffer) in buffers.into_iter().enumerate() {
            let transition = scheduler
                .interrupt(None, format!("barge-in-{index}"), VoiceInstant::ZERO)
                .expect("interrupt should advance epoch");
            assert_eq!(transition.current, Epoch::new((index + 1) as u64));

            block_on_ready(scheduler.inject_data(
                &NodeId::from("tts"),
                audio_frame(buffer, Epoch::new(index as u64), true),
            ))
            .expect("stale audio should be dropped without failing");
        }

        block_on_ready(scheduler.run_until_idle()).expect("run should succeed");

        assert_eq!(scheduler.current_epoch(), Epoch::new(3));
        assert_eq!(scheduler.stale_assistant_audio_count(), 3);
        let stats = scheduler
            .audio_buffer_stats()
            .expect("scheduler should expose store stats");
        assert_eq!(stats.release_count, 3);
        assert_eq!(stats.free_slots, 3);
        assert_eq!(stats.active_slots, 0);
    }

    #[test]
    fn current_epoch_assistant_audio_is_delivered() {
        let log = Rc::new(RefCell::new(Vec::new()));
        let (store, buffer) = audio_store_with_one_buffer();
        let mut scheduler = Scheduler::with_audio_buffer_store(
            topology_with_route(
                &["tts", "playback"],
                "tts",
                "playback",
                EdgeRoute::assistant_output(),
            ),
            vec![
                Box::new(RecordingProcessor::forwarder("tts", log.clone())),
                Box::new(RecordingProcessor::new("playback", log.clone())),
            ],
            SchedulerConfig::default(),
            store,
        )
        .expect("scheduler should build");

        block_on_ready(
            scheduler.inject_data(&NodeId::from("tts"), audio_frame(buffer, Epoch::ZERO, true)),
        )
        .expect("current audio should enqueue");
        block_on_ready(scheduler.run_until_idle()).expect("run should succeed");

        assert!(
            log.borrow()
                .contains(&Recorded::Data("playback:assistant_audio:0".to_owned()))
        );
        assert_eq!(scheduler.stale_assistant_audio_count(), 0);
        assert_eq!(
            scheduler
                .audio_buffer_stats()
                .expect("stats should exist")
                .release_count,
            0
        );
    }

    #[test]
    fn stale_epoch_user_audio_is_not_output_gated() {
        let log = Rc::new(RefCell::new(Vec::new()));
        let (store, buffer) = audio_store_with_one_buffer();
        let mut scheduler = Scheduler::with_audio_buffer_store(
            topology_with_route(
                &["source", "target"],
                "source",
                "target",
                EdgeRoute::assistant_output(),
            ),
            vec![
                Box::new(RecordingProcessor::forwarder("source", log.clone())),
                Box::new(RecordingProcessor::new("target", log.clone())),
            ],
            SchedulerConfig::default(),
            store,
        )
        .expect("scheduler should build");

        scheduler
            .interrupt(None, "barge-in", VoiceInstant::ZERO)
            .expect("interrupt should advance epoch");
        block_on_ready(scheduler.inject_data(
            &NodeId::from("source"),
            audio_frame(buffer, Epoch::ZERO, false),
        ))
        .expect("user audio should enqueue");
        block_on_ready(scheduler.run_until_idle()).expect("run should succeed");

        assert!(
            log.borrow()
                .contains(&Recorded::Data("target:user_audio:0".to_owned()))
        );
        assert_eq!(scheduler.stale_assistant_audio_count(), 0);
        assert_eq!(
            scheduler
                .audio_buffer_stats()
                .expect("stats should exist")
                .release_count,
            0
        );
    }

    #[test]
    fn shutdown_drains_queued_audio_and_releases_buffer() {
        let log = Rc::new(RefCell::new(Vec::new()));
        let (store, buffer) = audio_store_with_one_buffer();
        let mut scheduler = Scheduler::with_audio_buffer_store(
            topology_with_route(&["source", "sink"], "source", "sink", EdgeRoute::data()),
            vec![
                Box::new(RecordingProcessor::forwarder("source", log.clone())),
                Box::new(RecordingProcessor::new("sink", log.clone())),
            ],
            SchedulerConfig::default(),
            store,
        )
        .expect("scheduler should build");

        block_on_ready(scheduler.inject_data(
            &NodeId::from("source"),
            audio_frame(buffer, Epoch::ZERO, true),
        ))
        .expect("audio should enqueue");
        block_on_ready(scheduler.shutdown(VoiceInstant::ZERO, "shutdown"))
            .expect("shutdown should succeed");

        assert!(
            !log.borrow()
                .contains(&Recorded::Data("sink:assistant_audio:0".to_owned()))
        );
        let stats = scheduler
            .audio_buffer_stats()
            .expect("scheduler should expose store stats");
        assert_eq!(stats.release_count, 1);
        assert_eq!(stats.free_slots, 1);
    }

    #[test]
    fn shutdown_reaches_every_processor() {
        let log = Rc::new(RefCell::new(Vec::new()));
        let mut scheduler = scheduler(
            topology(&["a", "b"], &[]),
            vec![
                Box::new(RecordingProcessor::new("a", log.clone())),
                Box::new(RecordingProcessor::new("b", log.clone())),
            ],
        );

        block_on_ready(scheduler.start()).expect("start should succeed");
        block_on_ready(scheduler.shutdown(VoiceInstant::ZERO, "shutdown"))
            .expect("shutdown should succeed");

        assert!(
            log.borrow()
                .contains(&Recorded::Control("a:shutdown".to_owned()))
        );
        assert!(
            log.borrow()
                .contains(&Recorded::Control("b:shutdown".to_owned()))
        );
        assert_eq!(scheduler.status(), SchedulerStatus::Stopped);
    }

    #[test]
    fn processor_error_emits_typed_error_and_fails_scheduler() {
        let mut scheduler = scheduler(
            topology(&["bad"], &[]),
            vec![Box::new(ErrorProcessor {
                id: NodeId::from("bad"),
            })],
        );

        let error = block_on_ready(scheduler.inject_data(&NodeId::from("bad"), text_frame("boom")))
            .expect_err("processor should fail");

        assert_eq!(error.kind, VoiceErrorKind::Internal);
        assert_eq!(scheduler.status(), SchedulerStatus::Failed);
        assert!(matches!(
            scheduler.system_frames().last(),
            Some(SystemFrame::Error { .. })
        ));
        assert!(matches!(
            scheduler.events().last(),
            Some(VoiceEvent::Error { .. })
        ));
    }
}
