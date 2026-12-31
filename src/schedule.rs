//! Offline timing replay. All recorded work stays in guest order.
use super::{PathBuf, Result, ensure, frames, fs, trace};
mod audio;
mod model;
use model::{Event, FRAME, PANEL, Replay, Time, US, display, mailbox, replay};
#[cfg(test)]
mod tests;

#[derive(clap::Args)]
pub struct Options {
    #[arg(required = true)]
    logs: Vec<PathBuf>,
    /// Additional cost in microseconds on every slice (stress test).
    #[arg(long, default_value_t = 0, conflicts_with = "observed")]
    overhead_us: u32,
    /// Preserve measured completion gaps including original pacing.
    #[arg(long)]
    observed: bool,
    /// Sweep equally spaced initial phases per panel period.
    #[arg(long, default_value_t = 1, value_parser = clap::value_parser!(u32).range(1..=2048))]
    phases: u32,
    /// Explicit delays in microseconds instead of the default sweep.
    #[arg(long, value_delimiter = ',')]
    delay_us: Vec<u32>,
    /// Separate sound playout delay. Defaults to the video delay.
    #[arg(long)]
    audio_delay_us: Option<u32>,
    /// Per-slice timing for diagnosing the worst backlog.
    #[arg(long)]
    timeline: bool,
}

fn us(t: Time) -> f64 {
    t as f64 / US as f64
}

fn timeline(name: &str, r: &Replay) {
    for (i, e) in r.events.iter().enumerate() {
        println!(
            "\"{name}\",{},{},{:.3},{:.3},{:.3},{:.3}",
            i + 1,
            e.frame,
            us(e.poll),
            us(e.finish),
            us(e.end),
            us(e.finish.saturating_sub(e.end))
        );
    }
}

fn delays(opts: &Options, r: &Replay, panel_min: Time) -> Vec<Time> {
    if !opts.delay_us.is_empty() {
        return opts.delay_us.iter().map(|&x| Time::from(x) * US).collect();
    }
    let mut v = vec![
        0,
        FRAME / 2,
        FRAME,
        2 * FRAME,
        r.minimum.div_ceil(US) * US,
        panel_min.div_ceil(US) * US,
        r.audio.minimum.div_ceil(US) * US,
    ];
    v.sort_unstable();
    v.dedup();
    v
}

fn late(events: &[Event], delay: Time) -> usize {
    events.iter().filter(|e| e.finish > e.end + delay).count()
}

fn report(opts: &Options, name: &str, r: &Replay, (period, phase): (Time, Time), delay: Time) {
    let d = display(&r.images, period, phase, delay);
    let published = d.eligible - d.repeats;
    let sound = opts.audio_delay_us.map_or(delay, |x| Time::from(x) * US);
    let (late_audio, blocks) = r.audio.stats(sound);
    let age = us(d.age) / published.max(1) as f64;
    let press = us(d.weighted) / (2.0 * d.weight.max(1) as f64);
    println!(
        concat!(
            "\"{}\",{:.3},{:.3},{:.3},{},{},{},{},{},{},",
            "{:.3},{},{:.3},{:.3},{:.3},{:.3},{:.3},{},{},{:.3},{:.3}"
        ),
        name,
        us(period),
        us(phase),
        us(delay),
        late(&r.events, delay),
        late(&r.images, delay),
        d.eligible,
        d.missed,
        d.repeats,
        d.queued,
        us(r.minimum),
        r.critical,
        us(d.required),
        us(r.audio.minimum),
        age,
        press,
        us(d.worst),
        late_audio,
        blocks,
        us(sound),
        us(mailbox(&r.images, period, phase))
    );
}

fn sweep(opts: &Options, name: &str, r: &Replay) {
    for period in [PANEL, 2 * FRAME] {
        for k in 0..opts.phases {
            let phase = period * Time::from(k) / Time::from(opts.phases);
            let required = display(&r.images, period, phase, 0).required;
            for delay in delays(opts, r, required) {
                report(opts, name, r, (period, phase), delay);
            }
        }
    }
}

pub fn run(opts: Options) -> Result<()> {
    let mut reference: Option<Vec<trace::Slice>> = None;
    if opts.timeline {
        println!("build,slice,frame,poll_us,finish_us,guest_end_us,backlog_us");
    } else {
        println!(concat!(
            "build,period_us,phase_us,delay_us,late_slices,late_frames,slots,",
            "missed_slots,repeats,pending_images,slice_min_us,peak_frame,panel_min_us,",
            "audio_min_us,poll_age_us,mean_press_us,worst_press_us,late_blocks,pending_blocks,\
            audio_delay_us,mailbox_press_us"
        ));
    }
    for path in &opts.logs {
        let text = fs::read_to_string(path)?;
        ensure!(
            text.lines().any(|l| l.starts_with("DMG CPU=40000000 ")),
            "expected 40 MHz DMG trace"
        );
        for clock in text.lines().filter_map(|l| l.strip_prefix("core_khz=")) {
            ensure!(clock.parse::<u32>()? <= 40_000, "clock exceeded 40 MHz");
        }
        let stream = trace::board(&text)?;
        frames::frames(&stream)?;
        if let Some(first) = &reference {
            ensure!(
                trace::aligned(first, &stream),
                "different replay boundaries"
            );
        }
        let name = path
            .file_stem()
            .ok_or_else(|| anyhow::anyhow!("missing name for {}", path.display()))?
            .to_string_lossy()
            .replace('"', "\"\"");
        let r = replay(&stream, Time::from(opts.overhead_us) * US, opts.observed);
        if opts.timeline {
            timeline(&name, &r)
        } else {
            sweep(&opts, &name, &r)
        }
        reference.get_or_insert(stream);
    }
    Ok(())
}
