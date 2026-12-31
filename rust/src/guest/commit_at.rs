// Keep the normal commit call unchanged in non-diagnostic firmware.
macro_rules! commit_at {
    ($ctx:expr, $cause:expr) => {{
        #[cfg(barrier_probe)]
        app::barriers::commit($ctx, $cause);
        #[cfg(not(barrier_probe))]
        s3_commit($ctx)
    }};
}
