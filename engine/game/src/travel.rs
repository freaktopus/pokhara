//! The story's travel shots: the player taken along a way the page gives, by the ride they are on (`saptara_sim::way`),
//! with nobody at the keys. The page holds the camera (`landmarks::look`).

use std::sync::Mutex;

use saptara_sim::people::{Stroll, Walker};
use saptara_sim::way::Way;
use saptara_sim::{Controls, Scooter, boat::Boat};
use wasm_bindgen::prelude::*;

/// The way, and whether they have set off on it.
static WAY: Mutex<Option<(Way, bool)>> = Mutex::new(None);

/// Takes the player along a way in the ground's metres: `[pace (m/s), x, z, x, z, …]`, from where a `respawn` put them
/// and already moving; to a stop at its end. An empty list gives the controls back.
#[wasm_bindgen]
pub fn travel(way: Vec<f32>) {
    let made = way.split_first().and_then(|(pace, rest)| Way::new(rest.as_chunks::<2>().0.to_vec(), *pace));
    *WAY.lock().unwrap_or_else(|e| e.into_inner()) = made.map(|w| (w, false));
}

/// Asks the way what to do, and whether they only set off now. None when nobody is being taken.
fn led<T>(ask: impl FnOnce(&mut Way, bool) -> T) -> Option<T> {
    let mut way = WAY.lock().unwrap_or_else(|e| e.into_inner());
    let (way, moving) = way.as_mut()?;
    Some(ask(way, !std::mem::replace(moving, true)))
}

pub(crate) fn scooter(s: &mut Scooter) -> Option<Controls> {
    led(|way, first| {
        if first {
            s.speed = way.pace;
        }
        way.ride(s)
    })
}

pub(crate) fn boat(b: &mut Boat) -> Option<Controls> {
    led(|way, first| {
        if first {
            b.speed = way.pace;
        }
        way.ahead([b.x, b.z], 6.0).map_or(Controls::default(), |to| b.toward(to, 1.0))
    })
}

pub(crate) fn feet(w: &mut Walker) -> Option<Stroll> {
    led(|way, first| {
        if first {
            w.speed = way.pace;
        }
        way.walk([w.x, w.z], w.heading)
    })
}
