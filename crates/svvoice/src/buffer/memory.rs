use std::cell::Cell;

use crate::audio::{AudioFormat, AudioFrameRef, AudioFrameShape, SampleFormat, SampleRange};
use crate::buffer::{
    AudioBufferStats, AudioBufferStore, AudioReadLease, AudioReadSamples, AudioWriteLease,
    AudioWriteSamples,
};
use crate::error::{VoiceError, VoiceErrorKind};
use crate::ids::BufferId;

#[derive(Debug, Default)]
pub struct MemoryAudioBufferStore {
    slots: Vec<Slot>,
    free_slots: Vec<u32>,
    acquire_count: u64,
    release_count: u64,
    stale_resolution_count: Cell<u64>,
}

#[derive(Debug)]
struct Slot {
    generation: u32,
    state: SlotState,
    shape: AudioFrameShape,
    data: SlotData,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SlotState {
    Active,
    Free,
    Retired,
}

#[derive(Debug)]
enum SlotData {
    F32(Vec<f32>),
    I16(Vec<i16>),
}

impl MemoryAudioBufferStore {
    pub fn new() -> Self {
        Self::default()
    }

    fn validate_shape(shape: AudioFrameShape) -> Result<usize, VoiceError> {
        if !shape.is_interleaved() {
            return Err(buffer_error(
                "planar audio buffers are not supported by the memory store",
            ));
        }

        shape.total_elements().ok_or_else(|| {
            buffer_error("audio buffer shape has zero channels or too many elements")
        })
    }

    fn resolve_active(&self, id: BufferId) -> Result<&Slot, VoiceError> {
        let Some(slot) = self.slots.get(id.slot as usize) else {
            return Err(self.stale_error(format!("buffer slot {} does not exist", id.slot)));
        };

        if slot.generation != id.generation {
            return Err(self.stale_error(format!(
                "buffer slot {} generation {} is stale; current generation is {}",
                id.slot, id.generation, slot.generation
            )));
        }

        if slot.state != SlotState::Active {
            return Err(buffer_error(format!(
                "buffer slot {} is not active",
                id.slot
            )));
        }

        Ok(slot)
    }

    fn resolve_active_mut(&mut self, id: BufferId) -> Result<&mut Slot, VoiceError> {
        let index = id.slot as usize;
        let Some(slot) = self.slots.get(index) else {
            self.bump_stale_resolution_count();
            return Err(stale_error(format!(
                "buffer slot {} does not exist",
                id.slot
            )));
        };

        if slot.generation != id.generation {
            self.bump_stale_resolution_count();
            return Err(stale_error(format!(
                "buffer slot {} generation {} is stale; current generation is {}",
                id.slot, id.generation, slot.generation
            )));
        }

        if slot.state != SlotState::Active {
            return Err(buffer_error(format!(
                "buffer slot {} is not active",
                id.slot
            )));
        }

        Ok(&mut self.slots[index])
    }

    fn stale_error(&self, message: impl Into<String>) -> VoiceError {
        self.bump_stale_resolution_count();
        stale_error(message)
    }

    fn bump_stale_resolution_count(&self) {
        self.stale_resolution_count
            .set(self.stale_resolution_count.get().saturating_add(1));
    }

    fn lease_bounds(
        slot: &Slot,
        expected_format: Option<AudioFormat>,
        range: SampleRange,
    ) -> Result<(usize, usize), VoiceError> {
        if let Some(expected_format) = expected_format {
            if expected_format != slot.shape.format {
                return Err(buffer_error(format!(
                    "audio frame format {:?} does not match buffer format {:?}",
                    expected_format, slot.shape.format
                )));
            }
        }

        if !slot.shape.is_interleaved() {
            return Err(buffer_error(
                "planar audio buffers are not supported by the memory store",
            ));
        }

        let end = range
            .end_exclusive()
            .ok_or_else(|| buffer_error("audio frame range overflows u32"))?;
        if end > slot.shape.samples_per_channel {
            return Err(buffer_error(format!(
                "audio frame range {:?} exceeds buffer length {}",
                range, slot.shape.samples_per_channel
            )));
        }

        let (offset, len) = range
            .to_interleaved_elements(slot.shape.channels())
            .ok_or_else(|| buffer_error("audio frame range cannot be resolved"))?;
        let end = offset
            .checked_add(len)
            .ok_or_else(|| buffer_error("audio frame range overflows element bounds"))?;

        if end > slot.data.len() {
            return Err(buffer_error(format!(
                "audio frame element range {}..{} exceeds backing length {}",
                offset,
                end,
                slot.data.len()
            )));
        }

        Ok((offset, len))
    }
}

impl AudioBufferStore for MemoryAudioBufferStore {
    fn acquire(&mut self, shape: AudioFrameShape) -> Result<BufferId, VoiceError> {
        Self::validate_shape(shape)?;

        self.acquire_count = self.acquire_count.saturating_add(1);

        if let Some(slot_index) = self.free_slots.pop() {
            let slot = &mut self.slots[slot_index as usize];
            slot.shape = shape;
            slot.data.resize_for_shape(shape)?;
            slot.state = SlotState::Active;
            return Ok(BufferId::new(slot_index, slot.generation));
        }

        let slot_index = u32::try_from(self.slots.len())
            .map_err(|_| buffer_error("audio buffer store exceeded u32 slot capacity"))?;
        self.slots.push(Slot {
            generation: 0,
            state: SlotState::Active,
            shape,
            data: SlotData::new(shape)?,
        });

        Ok(BufferId::new(slot_index, 0))
    }

    fn release(&mut self, id: BufferId) -> Result<(), VoiceError> {
        let should_reuse = {
            let slot = self.resolve_active_mut(id)?;

            if slot.generation == u32::MAX {
                slot.state = SlotState::Retired;
                false
            } else {
                slot.generation += 1;
                slot.state = SlotState::Free;
                true
            }
        };

        if should_reuse {
            self.free_slots.push(id.slot);
        }

        self.release_count = self.release_count.saturating_add(1);
        Ok(())
    }

    fn read(&self, id: BufferId) -> Result<AudioReadLease<'_>, VoiceError> {
        let slot = self.resolve_active(id)?;
        let range = slot.shape.full_range();
        let (offset, len) = Self::lease_bounds(slot, None, range)?;
        Ok(slot.read_lease(range, offset, len))
    }

    fn write(&mut self, id: BufferId) -> Result<AudioWriteLease<'_>, VoiceError> {
        let slot = self.resolve_active_mut(id)?;
        let range = slot.shape.full_range();
        let (offset, len) = Self::lease_bounds(slot, None, range)?;
        Ok(slot.write_lease(range, offset, len))
    }

    fn read_frame(&self, frame: AudioFrameRef) -> Result<AudioReadLease<'_>, VoiceError> {
        let slot = self.resolve_active(frame.buffer)?;
        let (offset, len) = Self::lease_bounds(slot, Some(frame.format), frame.range)?;
        Ok(slot.read_lease(frame.range, offset, len))
    }

    fn write_frame(&mut self, frame: AudioFrameRef) -> Result<AudioWriteLease<'_>, VoiceError> {
        let slot = self.resolve_active_mut(frame.buffer)?;
        let (offset, len) = Self::lease_bounds(slot, Some(frame.format), frame.range)?;
        Ok(slot.write_lease(frame.range, offset, len))
    }

    fn shape(&self, id: BufferId) -> Result<AudioFrameShape, VoiceError> {
        Ok(self.resolve_active(id)?.shape)
    }

    fn stats(&self) -> AudioBufferStats {
        let mut stats = AudioBufferStats {
            acquire_count: self.acquire_count,
            release_count: self.release_count,
            stale_resolution_count: self.stale_resolution_count.get(),
            ..AudioBufferStats::default()
        };

        for slot in &self.slots {
            match slot.state {
                SlotState::Active => stats.active_slots += 1,
                SlotState::Free => stats.free_slots += 1,
                SlotState::Retired => stats.retired_slots += 1,
            }
        }

        stats
    }
}

impl Slot {
    fn read_lease(&self, range: SampleRange, offset: usize, len: usize) -> AudioReadLease<'_> {
        AudioReadLease {
            format: self.shape.format,
            range,
            samples: self.data.read_samples(offset, len),
        }
    }

    fn write_lease(
        &mut self,
        range: SampleRange,
        offset: usize,
        len: usize,
    ) -> AudioWriteLease<'_> {
        AudioWriteLease {
            format: self.shape.format,
            range,
            samples: self.data.write_samples(offset, len),
        }
    }
}

impl SlotData {
    fn new(shape: AudioFrameShape) -> Result<Self, VoiceError> {
        let len = MemoryAudioBufferStore::validate_shape(shape)?;
        Ok(match shape.sample_format() {
            SampleFormat::F32 => Self::F32(vec![0.0; len]),
            SampleFormat::I16 => Self::I16(vec![0; len]),
        })
    }

    fn resize_for_shape(&mut self, shape: AudioFrameShape) -> Result<(), VoiceError> {
        let len = MemoryAudioBufferStore::validate_shape(shape)?;
        match (self, shape.sample_format()) {
            (Self::F32(samples), SampleFormat::F32) => {
                samples.resize(len, 0.0);
            }
            (Self::I16(samples), SampleFormat::I16) => {
                samples.resize(len, 0);
            }
            (slot, SampleFormat::F32) => {
                *slot = Self::F32(vec![0.0; len]);
            }
            (slot, SampleFormat::I16) => {
                *slot = Self::I16(vec![0; len]);
            }
        }
        Ok(())
    }

    fn len(&self) -> usize {
        match self {
            Self::F32(samples) => samples.len(),
            Self::I16(samples) => samples.len(),
        }
    }

    fn read_samples(&self, offset: usize, len: usize) -> AudioReadSamples<'_> {
        match self {
            Self::F32(samples) => AudioReadSamples::F32(&samples[offset..offset + len]),
            Self::I16(samples) => AudioReadSamples::I16(&samples[offset..offset + len]),
        }
    }

    fn write_samples(&mut self, offset: usize, len: usize) -> AudioWriteSamples<'_> {
        match self {
            Self::F32(samples) => AudioWriteSamples::F32(&mut samples[offset..offset + len]),
            Self::I16(samples) => AudioWriteSamples::I16(&mut samples[offset..offset + len]),
        }
    }
}

fn buffer_error(message: impl Into<String>) -> VoiceError {
    VoiceError::new(VoiceErrorKind::Buffer, message)
}

fn stale_error(message: impl Into<String>) -> VoiceError {
    VoiceError::new(VoiceErrorKind::StaleBuffer, message)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::audio::AudioSource;
    use crate::ids::Epoch;
    use crate::time::VoiceInstant;

    fn frame(
        buffer: BufferId,
        range: SampleRange,
        format: AudioFormat,
        epoch: Epoch,
    ) -> AudioFrameRef {
        AudioFrameRef::new(
            buffer,
            range,
            format,
            epoch,
            VoiceInstant::ZERO,
            AudioSource::Test,
        )
    }

    fn assert_err_kind<T>(result: Result<T, VoiceError>, kind: VoiceErrorKind) {
        match result {
            Ok(_) => panic!("expected {kind:?} error"),
            Err(error) => assert_eq!(error.kind, kind),
        }
    }

    fn write_f32(store: &mut MemoryAudioBufferStore, id: BufferId, values: &[f32]) {
        let lease = store.write(id).unwrap();
        match lease.samples {
            AudioWriteSamples::F32(samples) => samples.copy_from_slice(values),
            AudioWriteSamples::I16(_) => panic!("expected f32 write lease"),
        }
    }

    fn read_f32(store: &MemoryAudioBufferStore, id: BufferId) -> Vec<f32> {
        let lease = store.read(id).unwrap();
        match lease.samples {
            AudioReadSamples::F32(samples) => samples.to_vec(),
            AudioReadSamples::I16(_) => panic!("expected f32 read lease"),
        }
    }

    fn write_i16(store: &mut MemoryAudioBufferStore, id: BufferId, values: &[i16]) {
        let lease = store.write(id).unwrap();
        match lease.samples {
            AudioWriteSamples::I16(samples) => samples.copy_from_slice(values),
            AudioWriteSamples::F32(_) => panic!("expected i16 write lease"),
        }
    }

    fn read_i16(store: &MemoryAudioBufferStore, id: BufferId) -> Vec<i16> {
        let lease = store.read(id).unwrap();
        match lease.samples {
            AudioReadSamples::I16(samples) => samples.to_vec(),
            AudioReadSamples::F32(_) => panic!("expected i16 read lease"),
        }
    }

    #[test]
    fn store_trait_is_object_safe() {
        let mut store = MemoryAudioBufferStore::new();
        let _store: &mut dyn AudioBufferStore = &mut store;
    }

    #[test]
    fn acquire_write_read_roundtrip_for_f32() {
        let mut store = MemoryAudioBufferStore::new();
        let id = store
            .acquire(AudioFrameShape::new(AudioFormat::F32Mono48k, 4))
            .unwrap();

        write_f32(&mut store, id, &[0.25, 0.5, 0.75, 1.0]);

        assert_eq!(read_f32(&store, id), vec![0.25, 0.5, 0.75, 1.0]);
    }

    #[test]
    fn acquire_write_read_roundtrip_for_i16() {
        let mut store = MemoryAudioBufferStore::new();
        let id = store
            .acquire(AudioFrameShape::new(AudioFormat::Pcm16Mono16k, 4))
            .unwrap();

        write_i16(&mut store, id, &[1, -2, 3, -4]);

        assert_eq!(read_i16(&store, id), vec![1, -2, 3, -4]);
    }

    #[test]
    fn released_slot_cannot_be_read() {
        let mut store = MemoryAudioBufferStore::new();
        let id = store
            .acquire(AudioFrameShape::new(AudioFormat::F32Mono48k, 4))
            .unwrap();

        store.release(id).unwrap();

        let current_generation_id = BufferId::new(id.slot, id.generation + 1);
        assert_err_kind(store.read(current_generation_id), VoiceErrorKind::Buffer);
    }

    #[test]
    fn release_then_reacquire_increments_generation() {
        let mut store = MemoryAudioBufferStore::new();
        let id = store
            .acquire(AudioFrameShape::new(AudioFormat::F32Mono48k, 4))
            .unwrap();

        store.release(id).unwrap();
        let next = store
            .acquire(AudioFrameShape::new(AudioFormat::F32Mono48k, 4))
            .unwrap();

        assert_eq!(next.slot, id.slot);
        assert_eq!(next.generation, id.generation + 1);
    }

    #[test]
    fn released_slot_can_be_reacquired_with_different_shape() {
        let mut store = MemoryAudioBufferStore::new();
        let id = store
            .acquire(AudioFrameShape::new(AudioFormat::F32Mono48k, 2))
            .unwrap();

        store.release(id).unwrap();
        let next_shape = AudioFrameShape::new(AudioFormat::Pcm16Mono16k, 3);
        let next = store.acquire(next_shape).unwrap();

        assert_eq!(next.slot, id.slot);
        assert_eq!(next.generation, id.generation + 1);
        assert_eq!(store.shape(next).unwrap(), next_shape);

        write_i16(&mut store, next, &[7, 8, 9]);
        assert_eq!(read_i16(&store, next), vec![7, 8, 9]);
    }

    #[test]
    fn stale_buffer_id_fails_resolution() {
        let mut store = MemoryAudioBufferStore::new();
        let id = store
            .acquire(AudioFrameShape::new(AudioFormat::F32Mono48k, 4))
            .unwrap();

        store.release(id).unwrap();

        assert_err_kind(store.read(id), VoiceErrorKind::StaleBuffer);
    }

    #[test]
    fn stale_audio_frame_ref_fails_resolution() {
        let mut store = MemoryAudioBufferStore::new();
        let id = store
            .acquire(AudioFrameShape::new(AudioFormat::F32Mono48k, 4))
            .unwrap();
        let audio = frame(
            id,
            SampleRange::full(4),
            AudioFormat::F32Mono48k,
            Epoch::ZERO,
        );

        store.release(id).unwrap();

        assert_err_kind(store.read_frame(audio), VoiceErrorKind::StaleBuffer);
    }

    #[test]
    fn read_frame_resolves_requested_subrange_only() {
        let mut store = MemoryAudioBufferStore::new();
        let id = store
            .acquire(AudioFrameShape::new(AudioFormat::F32Mono48k, 5))
            .unwrap();
        write_f32(&mut store, id, &[1.0, 2.0, 3.0, 4.0, 5.0]);

        let audio = frame(
            id,
            SampleRange::new(1, 3),
            AudioFormat::F32Mono48k,
            Epoch::ZERO,
        );
        let lease = store.read_frame(audio).unwrap();

        match lease.samples {
            AudioReadSamples::F32(samples) => assert_eq!(samples, &[2.0, 3.0, 4.0]),
            AudioReadSamples::I16(_) => panic!("expected f32 read lease"),
        }
    }

    #[test]
    fn write_frame_writes_requested_subrange_only() {
        let mut store = MemoryAudioBufferStore::new();
        let id = store
            .acquire(AudioFrameShape::new(AudioFormat::F32Mono48k, 4))
            .unwrap();
        let audio = frame(
            id,
            SampleRange::new(1, 2),
            AudioFormat::F32Mono48k,
            Epoch::ZERO,
        );

        let lease = store.write_frame(audio).unwrap();
        match lease.samples {
            AudioWriteSamples::F32(samples) => samples.copy_from_slice(&[8.0, 9.0]),
            AudioWriteSamples::I16(_) => panic!("expected f32 write lease"),
        }

        assert_eq!(read_f32(&store, id), vec![0.0, 8.0, 9.0, 0.0]);
    }

    #[test]
    fn two_channel_interleaved_subrange_resolves_element_window() {
        let mut store = MemoryAudioBufferStore::new();
        let format = AudioFormat::Custom {
            sample_format: SampleFormat::F32,
            sample_rate_hz: 48_000,
            channels: 2,
            interleaved: true,
        };
        let id = store.acquire(AudioFrameShape::new(format, 4)).unwrap();
        write_f32(
            &mut store,
            id,
            &[0.0, 1.0, 10.0, 11.0, 20.0, 21.0, 30.0, 31.0],
        );

        let audio = frame(id, SampleRange::new(1, 2), format, Epoch::ZERO);
        let lease = store.read_frame(audio).unwrap();

        match lease.samples {
            AudioReadSamples::F32(samples) => assert_eq!(samples, &[10.0, 11.0, 20.0, 21.0]),
            AudioReadSamples::I16(_) => panic!("expected f32 read lease"),
        }
    }

    #[test]
    fn range_overflow_is_rejected() {
        let mut store = MemoryAudioBufferStore::new();
        let id = store
            .acquire(AudioFrameShape::new(AudioFormat::F32Mono48k, 4))
            .unwrap();
        let audio = frame(
            id,
            SampleRange::new(u32::MAX, 1),
            AudioFormat::F32Mono48k,
            Epoch::ZERO,
        );

        assert_err_kind(store.read_frame(audio), VoiceErrorKind::Buffer);
    }

    #[test]
    fn out_of_bounds_range_is_rejected() {
        let mut store = MemoryAudioBufferStore::new();
        let id = store
            .acquire(AudioFrameShape::new(AudioFormat::F32Mono48k, 4))
            .unwrap();
        let audio = frame(
            id,
            SampleRange::new(3, 2),
            AudioFormat::F32Mono48k,
            Epoch::ZERO,
        );

        assert_err_kind(store.read_frame(audio), VoiceErrorKind::Buffer);
    }

    #[test]
    fn frame_format_mismatch_is_rejected() {
        let mut store = MemoryAudioBufferStore::new();
        let id = store
            .acquire(AudioFrameShape::new(AudioFormat::F32Mono48k, 4))
            .unwrap();
        let audio = frame(
            id,
            SampleRange::full(4),
            AudioFormat::F32Mono16k,
            Epoch::ZERO,
        );

        assert_err_kind(store.read_frame(audio), VoiceErrorKind::Buffer);
    }

    #[test]
    fn planar_custom_format_is_rejected() {
        let mut store = MemoryAudioBufferStore::new();
        let shape = AudioFrameShape::new(
            AudioFormat::Custom {
                sample_format: SampleFormat::F32,
                sample_rate_hz: 48_000,
                channels: 2,
                interleaved: false,
            },
            4,
        );

        assert_err_kind(store.acquire(shape), VoiceErrorKind::Buffer);
    }

    #[test]
    fn read_frame_does_not_validate_epoch() {
        let mut store = MemoryAudioBufferStore::new();
        let id = store
            .acquire(AudioFrameShape::new(AudioFormat::F32Mono48k, 2))
            .unwrap();
        write_f32(&mut store, id, &[4.0, 5.0]);
        let audio = frame(
            id,
            SampleRange::full(2),
            AudioFormat::F32Mono48k,
            Epoch::new(9_999),
        );

        let lease = store.read_frame(audio).unwrap();

        match lease.samples {
            AudioReadSamples::F32(samples) => assert_eq!(samples, &[4.0, 5.0]),
            AudioReadSamples::I16(_) => panic!("expected f32 read lease"),
        }
    }

    #[test]
    fn generation_overflow_retires_slot_instead_of_wrapping() {
        let mut store = MemoryAudioBufferStore::new();
        let shape = AudioFrameShape::new(AudioFormat::F32Mono48k, 2);
        store.slots.push(Slot {
            generation: u32::MAX,
            state: SlotState::Active,
            shape,
            data: SlotData::new(shape).unwrap(),
        });
        let max_id = BufferId::new(0, u32::MAX);

        store.release(max_id).unwrap();

        let stats = store.stats();
        assert_eq!(stats.active_slots, 0);
        assert_eq!(stats.free_slots, 0);
        assert_eq!(stats.retired_slots, 1);
        assert_eq!(stats.release_count, 1);

        let next = store.acquire(shape).unwrap();
        assert_eq!(next.slot, 1);
        assert_eq!(next.generation, 0);
    }

    #[test]
    fn stats_track_acquire_release_and_stale_resolution() {
        let mut store = MemoryAudioBufferStore::new();
        let first = store
            .acquire(AudioFrameShape::new(AudioFormat::F32Mono48k, 4))
            .unwrap();
        let _second = store
            .acquire(AudioFrameShape::new(AudioFormat::F32Mono48k, 4))
            .unwrap();

        store.release(first).unwrap();
        assert_err_kind(store.read(first), VoiceErrorKind::StaleBuffer);

        let stats = store.stats();
        assert_eq!(stats.active_slots, 1);
        assert_eq!(stats.free_slots, 1);
        assert_eq!(stats.retired_slots, 0);
        assert_eq!(stats.acquire_count, 2);
        assert_eq!(stats.release_count, 1);
        assert_eq!(stats.stale_resolution_count, 1);
    }
}
