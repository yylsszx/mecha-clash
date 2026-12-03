//! Abstract input state shared by the human keyboard mapping and the AI policy.
//! `held` is the current button state; `pressed`/`released` are one-frame edges.

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Input {
    pub left: bool,
    pub right: bool,
    pub up: bool,
    pub down: bool,
    pub jump: bool,
    pub dash: bool,
    pub light: bool,
    pub heavy: bool,
    pub shoot: bool,
    pub guard: bool,
    pub surge: bool,
}

impl Input {
    pub const NONE: Input = Input {
        left: false,
        right: false,
        up: false,
        down: false,
        jump: false,
        dash: false,
        light: false,
        heavy: false,
        shoot: false,
        guard: false,
        surge: false,
    };

    /// -1, 0 or 1 horizontal movement axis.
    #[inline]
    pub fn axis(&self) -> f32 {
        (self.right as i32 - self.left as i32) as f32
    }

    /// Buttons that went down this frame.
    pub fn pressed(&self, prev: &Input) -> Input {
        Input {
            left: self.left && !prev.left,
            right: self.right && !prev.right,
            up: self.up && !prev.up,
            down: self.down && !prev.down,
            jump: self.jump && !prev.jump,
            dash: self.dash && !prev.dash,
            light: self.light && !prev.light,
            heavy: self.heavy && !prev.heavy,
            shoot: self.shoot && !prev.shoot,
            guard: self.guard && !prev.guard,
            surge: self.surge && !prev.surge,
        }
    }

    /// Buttons that went up this frame.
    pub fn released(&self, prev: &Input) -> Input {
        Input {
            left: !self.left && prev.left,
            right: !self.right && prev.right,
            up: !self.up && prev.up,
            down: !self.down && prev.down,
            jump: !self.jump && prev.jump,
            dash: !self.dash && prev.dash,
            light: !self.light && prev.light,
            heavy: !self.heavy && prev.heavy,
            shoot: !self.shoot && prev.shoot,
            guard: !self.guard && prev.guard,
            surge: !self.surge && prev.surge,
        }
    }

    pub fn any_pressed(&self) -> bool {
        self.left
            || self.right
            || self.up
            || self.down
            || self.jump
            || self.dash
            || self.light
            || self.heavy
            || self.shoot
            || self.guard
            || self.surge
    }
}
