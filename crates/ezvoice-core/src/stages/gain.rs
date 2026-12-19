use super::db_to_lin;
use crate::Stage;

pub struct Gain {
    target: f32,
    current: f32,
}

impl Gain {
    pub fn new(db: f32) -> Self {
        let g = db_to_lin(db.clamp(-24.0, 24.0));
        Self { target: g, current: g }
    }

    pub fn set_db(&mut self, db: f32) {
        self.target = db_to_lin(db.clamp(-24.0, 24.0));
    }
}

impl Stage for Gain {
    fn process(&mut self, frame: &mut [f32]) {
        let n = frame.len().max(1) as f32;
        let step = (self.target - self.current) / n;
        for s in frame.iter_mut() {
            self.current += step;
            *s *= self.current;
        }
        self.current = self.target;
    }

    fn configure(&mut self, p: &crate::engine::ChainParams) {
        self.set_db(p.gain_db);
    }

    fn reset(&mut self) {
        self.current = self.target;
    }
}
