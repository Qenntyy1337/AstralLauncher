use std::time::SystemTime;

use eframe::egui::{Color32, Context, Id, LayerId, Order, Pos2};

const FLAKE_COUNT: usize = 130;
const MAX_RADIUS: f32 = 3.4;
const LAYER_ID: &str = "astral-snow-layer";

struct Flake {
    x: f32,
    y: f32,
    depth: f32,
    sway_phase: f32,
    sway_speed: f32,
}

pub struct Snow {
    flakes: Vec<Flake>,
    seed: u64,
}

impl Snow {
    pub fn new() -> Self {
        let seed = SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .map(|duration| duration.as_nanos() as u64)
            .unwrap_or(0x9E37_79B9_7F4A_7C15);
        Snow {
            flakes: Vec::new(),
            seed,
        }
    }

    fn next_random(&mut self) -> f32 {
        self.seed ^= self.seed << 13;
        self.seed ^= self.seed >> 7;
        self.seed ^= self.seed << 17;
        (self.seed >> 11) as f32 / (1u64 << 53) as f32
    }

    fn make_flake(&mut self, spawn_on_top: bool, width: f32, height: f32) -> Flake {
        let depth = 0.35 + 0.65 * self.next_random();
        let y = if spawn_on_top {
            -MAX_RADIUS - 10.0 * self.next_random()
        } else {
            height * self.next_random()
        };
        Flake {
            x: width * self.next_random(),
            y,
            depth,
            sway_phase: std::f32::consts::TAU * self.next_random(),
            sway_speed: 0.4 + 1.2 * self.next_random(),
        }
    }

    pub fn update(&mut self, ctx: &Context) {
        let screen = ctx.screen_rect();
        let width = screen.width();
        let height = screen.height();
        if width <= 1.0 || height <= 1.0 {
            return;
        }
        if self.flakes.len() < FLAKE_COUNT {
            while self.flakes.len() < FLAKE_COUNT {
                let flake = self.make_flake(false, width, height);
                self.flakes.push(flake);
            }
        }
        let dt = ctx.input(|input| input.stable_dt.clamp(0.001, 0.1));
        let elapsed = ctx.input(|input| input.time as f32);
        for index in 0..self.flakes.len() {
            let mut fell_out = false;
            {
                let flake = &mut self.flakes[index];
                let fall = (24.0 + 72.0 * flake.depth) * dt;
                let sway = (elapsed * flake.sway_speed + flake.sway_phase).sin()
                    * (8.0 + 16.0 * flake.depth)
                    * dt;
                flake.y += fall;
                flake.x += sway;
                if flake.x < -6.0 {
                    flake.x += width + 12.0;
                }
                if flake.x > width + 6.0 {
                    flake.x -= width + 12.0;
                }
                if flake.y > height + MAX_RADIUS {
                    fell_out = true;
                }
            }
            if fell_out {
                let fresh = self.make_flake(true, width, height);
                self.flakes[index] = fresh;
            }
        }
    }

    pub fn paint(&self, ctx: &Context) {
        if self.flakes.is_empty() {
            return;
        }
        let screen = ctx.screen_rect();
        if !screen.is_positive() {
            return;
        }
        let painter = ctx.layer_painter(LayerId::new(Order::Foreground, Id::new(LAYER_ID)));
        for flake in &self.flakes {
            let radius = 0.9 + 2.4 * flake.depth;
            let alpha = (44.0 + 148.0 * flake.depth) as u8;
            painter.circle_filled(
                Pos2::new(flake.x, flake.y),
                radius,
                Color32::from_rgba_unmultiplied(232, 240, 255, alpha),
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn random_stays_in_unit_range() {
        let mut snow = Snow::new();
        for _ in 0..1000 {
            let value = snow.next_random();
            assert!((0.0..=1.0).contains(&value));
        }
    }

    #[test]
    fn spawned_flakes_land_in_bounds() {
        let mut snow = Snow::new();
        for _ in 0..200 {
            let top = snow.make_flake(true, 1280.0, 720.0);
            assert!(top.y < 0.0);
            assert!(top.x >= 0.0 && top.x <= 1280.0);
            let mid = snow.make_flake(false, 1280.0, 720.0);
            assert!(mid.y >= 0.0 && mid.y <= 720.0);
        }
    }
}
