use crate::animation::*;
use std::collections::HashMap;

pub struct AnimationEngine {
    animations: HashMap<AnimationId, Animation>,
    running_animations: Vec<AnimationId>,
}

impl AnimationEngine {
    pub fn new() -> Self {
        Self {
            animations: HashMap::new(),
            running_animations: Vec::new(),
        }
    }

    pub fn create_animation(&mut self, animation: Animation) -> AnimationId {
        let id = animation.id;
        self.animations.insert(id, animation);
        id
    }

    pub fn start_animation(&mut self, id: AnimationId) {
        if let Some(anim) = self.animations.get_mut(&id) {
            anim.running = true;
            anim.paused = false;
            anim.elapsed_time = 0.0;

            if !self.running_animations.contains(&id) {
                self.running_animations.push(id);
            }
        }
    }

    pub fn pause_animation(&mut self, id: AnimationId) {
        if let Some(anim) = self.animations.get_mut(&id) {
            anim.paused = true;
        }
    }

    pub fn cancel_animation(&mut self, id: AnimationId) {
        if let Some(anim) = self.animations.get_mut(&id) {
            anim.running = false;
            anim.paused = false;

            self.running_animations
                .retain(|running_id| *running_id != id);
        }
    }

    pub fn update(&mut self, delta_time: f32) {
        for id in &self.running_animations {
            let anim = self.animations.get_mut(id).unwrap();

            if anim.paused {
                continue;
            }

            anim.elapsed_time += delta_time;

            if anim.is_complete() {
                if anim.repeat_count > 1 {
                    anim.repeat_count -= 1;
                    anim.elapsed_time = 0.0;

                    if anim.auto_reverse {
                        std::mem::swap(&mut anim.from_value, &mut anim.to_value);
                    }
                } else {
                    anim.running = false;
                }
            }
        }

        self.running_animations
            .retain(|id| self.animations.get(id).map(|a| a.running).unwrap_or(false));
    }

    pub fn get_animation_value(&self, id: AnimationId) -> Option<f32> {
        self.animations.get(&id).map(|anim| anim.current_value())
    }

    pub fn is_animation_running(&self, id: AnimationId) -> bool {
        self.animations
            .get(&id)
            .map(|anim| anim.running)
            .unwrap_or(false)
    }
}

impl Default for AnimationEngine {
    fn default() -> Self {
        Self::new()
    }
}
