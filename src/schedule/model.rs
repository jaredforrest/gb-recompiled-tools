use crate::trace::{DOTS, Slice};

// Units of 1 / DOTS microseconds keep fractional dot times exact.
pub type Time = u128;
pub const US: Time = DOTS as Time;
pub const FRAME: Time = 70_224 * 1_000_000;
pub const PANEL: Time = 33_334 * US;

#[derive(Clone, Copy)]
pub struct Event {
    pub poll: Time,
    pub finish: Time,
    pub end: Time,
    pub frame: usize,
}

pub struct Replay {
    pub events: Vec<Event>,
    pub images: Vec<Event>,
    pub audio: super::audio::Audio,
    pub critical: usize,
    pub minimum: Time,
}

pub fn replay(stream: &[Slice], overhead: Time, observed: bool) -> Replay {
    let mut events = Vec::new();
    let mut images = Vec::new();
    let (mut end, mut finish, mut minimum, mut critical) = (0, 0, 0, 0);
    for s in stream {
        let work = Time::from(s.work) * US;
        let poll = if observed {
            finish + (Time::from(s.b) * US).saturating_sub(work)
        } else {
            end.max(finish)
        };
        finish = poll + work + overhead;
        end += Time::from(s.ticks) * 1_000_000;
        let e = Event {
            poll,
            finish,
            end,
            frame: images.len() + 1,
        };
        if finish.saturating_sub(end) > minimum {
            minimum = finish - end;
            critical = e.frame;
        }
        events.push(e);
        if s.done == 1 {
            images.push(e);
        }
    }
    let audio = super::audio::Audio::from_events(&events);
    Replay {
        events,
        images,
        audio,
        critical,
        minimum,
    }
}

#[derive(Default)]
pub struct Slots {
    pub required: Time,
    pub eligible: usize,
    pub missed: usize,
    pub repeats: usize,
    pub queued: usize,
    pub age: Time,
    pub weighted: Time,
    pub weight: Time,
    pub worst: Time,
    previous: usize,
    last_poll: Option<Time>,
}

impl Slots {
    // A persistent press just after the previous published poll waits
    // until this slot. Integrate over arrival time, not over frame count.
    fn publish(&mut self, slot: Time, image: Event) {
        let age = slot - image.poll;
        self.age += age;
        if let Some(last) = self.last_poll {
            let duration = image.poll - last;
            self.weighted += duration * (2 * age + duration);
            self.weight += duration;
            self.worst = self.worst.max(slot - last);
        }
        self.last_poll = Some(image.poll);
    }

    fn visit(&mut self, images: &[Event], due: usize, ready: usize, target: Time, slot: Time) {
        if due == 0 {
            return;
        }
        let image = images[due - 1];
        self.required = self.required.max(image.finish.saturating_sub(target));
        self.eligible += 1;
        self.missed += usize::from(ready < due);
        let selected = ready.min(due);
        if selected == self.previous {
            self.repeats += 1;
        } else {
            self.publish(slot, images[selected - 1]);
        }
        self.previous = selected;
    }
}

// At each slot select the newest complete image whose guest timestamp is
// due. Hold the last one on a miss. Track repeats separately
// as a repeated selection need not be a deadline miss.
pub fn display(images: &[Event], period: Time, phase: Time, delay: Time) -> Slots {
    let mut out = Slots::default();
    let (mut due, mut ready, mut target) = (0, 0, phase);
    while due < images.len() {
        let slot = target + delay;
        while due < images.len() && images[due].end <= target {
            due += 1;
        }
        while ready < images.len() && images[ready].finish <= slot {
            ready += 1;
        }
        out.queued = out.queued.max(ready - out.previous);
        out.visit(images, due, ready, target, slot);
        target += period;
    }
    out
}

// Current free-running mailbox approximation. A panel slot takes the most
// recent completed frame even if its guest presentation time is in the future.
pub fn mailbox(images: &[Event], period: Time, phase: Time) -> Time {
    let (mut ready, mut slot) = (0, phase);
    let mut result = Slots::default();
    while ready < images.len() {
        let previous = ready;
        while ready < images.len() && images[ready].finish <= slot {
            ready += 1;
        }
        if ready > previous {
            result.publish(slot, images[ready - 1]);
        }
        slot += period;
    }
    result.weighted / (2 * result.weight.max(1))
}
