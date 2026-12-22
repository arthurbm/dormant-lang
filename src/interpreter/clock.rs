//! O relógio dos `sleep`s.

use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// A maior espera feita de uma vez, em milissegundos: a mesma do `setTimeout`,
/// que o Runtime usa. Um `sleep` mais longo dorme em fatias.
const MAX_SLICE_MS: f64 = 2_147_483_647.0;

/// Agora, em milissegundos inteiros desde 1970, como o `Date.now()`.
pub fn now_ms() -> f64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0.0, |elapsed| elapsed.as_millis() as f64)
}

/// Espera até o relógio chegar a `wake_at`. Se ele já passou, volta na hora.
pub fn sleep_until(wake_at: f64) {
    loop {
        let left = wake_at - now_ms();
        // `left` é `NaN` se a duração era `NaN`, e então não há o que esperar.
        if left.is_nan() || left <= 0.0 {
            return;
        }
        std::thread::sleep(Duration::from_secs_f64(left.min(MAX_SLICE_MS) / 1000.0));
    }
}
