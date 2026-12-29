//! Pure Snake game logic (no LVGL / hardware dependencies).

use std::collections::VecDeque;

pub const COLS: i32 = 25;
pub const ROWS: i32 = 17;
pub const INITIAL_LEN: usize = 4;
pub const INITIAL_OBSTACLES: usize = 5;
pub const MAX_OBSTACLES: usize = 18;
const BASE_TICK_MS: u32 = 145;
const MIN_TICK_MS: u32 = 70;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Direction {
    Up,
    Down,
    Left,
    Right,
}

impl Direction {
    pub fn opposite(self) -> Self {
        match self {
            Self::Up => Self::Down,
            Self::Down => Self::Up,
            Self::Left => Self::Right,
            Self::Right => Self::Left,
        }
    }

    pub fn delta(self) -> (i32, i32) {
        match self {
            Self::Up => (0, -1),
            Self::Down => (0, 1),
            Self::Left => (-1, 0),
            Self::Right => (1, 0),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    Ready,
    Playing,
    Paused,
    GameOver,
}

#[derive(Clone, Debug)]
pub struct Game {
    /// Head first, tail last.
    pub snake: VecDeque<(i32, i32)>,
    /// Snake positions before the most recent grid step (for smooth interpolation).
    pub prev_snake: Vec<(i32, i32)>,
    pub direction: Direction,
    input_queue: VecDeque<Direction>,
    pub food: (i32, i32),
    pub obstacles: Vec<(i32, i32)>,
    pub score: u32,
    pub best: u32,
    pub level: u32,
    pub phase: Phase,
    pub tick_ms: u32,
    tick_accum_ms: u32,
    rng: u64,
}

impl Game {
    pub fn new(seed: u64, best: u32) -> Self {
        let mut game = Self {
            snake: VecDeque::new(),
            prev_snake: Vec::new(),
            direction: Direction::Right,
            input_queue: VecDeque::new(),
            food: (0, 0),
            obstacles: Vec::new(),
            score: 0,
            best,
            level: 1,
            phase: Phase::Ready,
            tick_ms: BASE_TICK_MS,
            tick_accum_ms: 0,
            rng: seed.max(1),
        };
        game.reset_board();
        game
    }

    fn reset_board(&mut self) {
        self.snake.clear();
        let cy = ROWS / 2;
        let head_x = COLS / 2 - 2;
        for i in 0..INITIAL_LEN {
            self.snake.push_back((head_x - i as i32, cy));
        }
        self.prev_snake = self.snake.iter().copied().collect();
        self.direction = Direction::Right;
        self.input_queue.clear();
        self.obstacles.clear();
        self.score = 0;
        self.level = 1;
        self.tick_ms = BASE_TICK_MS;
        self.tick_accum_ms = 0;
        self.phase = Phase::Ready;
        for _ in 0..INITIAL_OBSTACLES {
            self.spawn_obstacle(4);
        }
        self.food = (0, 0);
        self.spawn_food();
    }

    pub fn restart(&mut self) {
        self.reset_board();
        self.phase = Phase::Playing;
    }

    /// Overlay tap / center D-pad button behavior.
    pub fn primary_action(&mut self) {
        match self.phase {
            Phase::Ready => {
                self.phase = Phase::Playing;
                self.tick_accum_ms = 0;
            }
            Phase::Playing => {
                self.phase = Phase::Paused;
            }
            Phase::Paused => {
                self.phase = Phase::Playing;
            }
            Phase::GameOver => {
                self.restart();
            }
        }
    }

    pub fn queue_direction(&mut self, dir: Direction) {
        if self.phase != Phase::Playing {
            return;
        }
        let last = self.input_queue.back().copied().unwrap_or(self.direction);
        if dir == last || dir == last.opposite() {
            return;
        }
        if self.input_queue.len() < 2 {
            self.input_queue.push_back(dir);
        }
    }

    pub fn update(&mut self, dt_ms: u32) {
        if self.phase != Phase::Playing {
            return;
        }
        self.tick_accum_ms = self.tick_accum_ms.saturating_add(dt_ms);
        let mut steps = 0;
        while self.phase == Phase::Playing && self.tick_accum_ms >= self.tick_ms && steps < 4 {
            self.tick_accum_ms -= self.tick_ms;
            self.step();
            steps += 1;
        }
        if self.phase != Phase::Playing {
            self.tick_accum_ms = 0;
        }
    }

    /// Grid step. Public for unit tests.
    pub fn step(&mut self) {
        if self.phase != Phase::Playing {
            return;
        }
        self.prev_snake = self.snake.iter().copied().collect();

        if let Some(dir) = self.input_queue.pop_front() {
            if dir != self.direction && dir != self.direction.opposite() {
                self.direction = dir;
            }
        }

        let (dx, dy) = self.direction.delta();
        let head = self.snake[0];
        let next = (head.0 + dx, head.1 + dy);
        let eating = next == self.food;

        let hits_wall = next.0 < 0 || next.0 >= COLS || next.1 < 0 || next.1 >= ROWS;
        let hits_obstacle = self.obstacles.contains(&next);
        let len = self.snake.len();
        let hits_body = self.snake.iter().enumerate().any(|(i, &c)| {
            // The tail cell is vacated on a non-growing move.
            c == next && (eating || i + 1 < len)
        });

        if hits_wall || hits_obstacle || hits_body {
            self.phase = Phase::GameOver;
            self.tick_accum_ms = 0;
            return;
        }

        self.snake.push_front(next);
        if eating {
            self.score += 1;
            if self.score > self.best {
                self.best = self.score;
            }
            self.level = 1 + self.score / 3;
            if self.score % 3 == 0 {
                self.spawn_obstacle(3);
            }
            self.tick_ms = BASE_TICK_MS
                .saturating_sub(self.score.saturating_mul(5))
                .max(MIN_TICK_MS);
            self.spawn_food();
        } else {
            self.snake.pop_back();
        }
    }

    /// Interpolation progress 0..1 between `prev_snake` and `snake`.
    pub fn progress(&self) -> f32 {
        match self.phase {
            Phase::Playing | Phase::Paused => {
                (self.tick_accum_ms as f32 / self.tick_ms as f32).clamp(0.0, 1.0)
            }
            Phase::Ready | Phase::GameOver => 1.0,
        }
    }

    pub fn is_occupied(&self, c: i32, r: i32) -> bool {
        self.snake.iter().any(|&p| p == (c, r))
            || self.obstacles.contains(&(c, r))
            || (c, r) == self.food
    }

    fn next_rand(&mut self) -> u64 {
        let mut x = self.rng;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.rng = x;
        x
    }

    fn random_cell(&mut self) -> (i32, i32) {
        let c = (self.next_rand() % COLS as u64) as i32;
        let r = (self.next_rand() % ROWS as u64) as i32;
        (c, r)
    }

    fn spawn_food(&mut self) {
        for _ in 0..512 {
            let (c, r) = self.random_cell();
            if self.snake.iter().any(|&p| p == (c, r)) {
                continue;
            }
            if self.obstacles.contains(&(c, r)) {
                continue;
            }
            self.food = (c, r);
            return;
        }
        // Extremely dense board fallback: scan deterministically.
        for r in 0..ROWS {
            for c in 0..COLS {
                if !self.is_occupied(c, r) || ((c, r) == self.food) {
                    if !self.snake.iter().any(|&p| p == (c, r))
                        && !self.obstacles.contains(&(c, r))
                    {
                        self.food = (c, r);
                        return;
                    }
                }
            }
        }
    }

    fn spawn_obstacle(&mut self, avoid_head_radius: i32) {
        if self.obstacles.len() >= MAX_OBSTACLES {
            return;
        }
        let head = *self.snake.front().unwrap_or(&(0, 0));
        let (fdx, fdy) = self.direction.delta();
        for _ in 0..256 {
            let (c, r) = self.random_cell();
            if self.snake.iter().any(|&p| p == (c, r)) {
                continue;
            }
            if self.obstacles.contains(&(c, r)) || (c, r) == self.food {
                continue;
            }
            let manhattan = (c - head.0).abs() + (r - head.1).abs();
            if manhattan < avoid_head_radius {
                continue;
            }
            // Do not spawn in the immediate forward corridor of the snake.
            let ahead = (c - head.0) * fdx + (r - head.1) * fdy;
            let lateral = ((c - head.0) * fdy - (r - head.1) * fdx).abs();
            if ahead > 0 && ahead <= 6 && lateral <= 1 {
                continue;
            }
            self.obstacles.push((c, r));
            return;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn started(seed: u64) -> Game {
        let mut g = Game::new(seed, 0);
        g.primary_action();
        assert_eq!(g.phase, Phase::Playing);
        g
    }

    #[test]
    fn initial_state_is_valid() {
        let g = Game::new(0x12345678, 7);
        assert_eq!(g.phase, Phase::Ready);
        assert_eq!(g.snake.len(), INITIAL_LEN);
        assert_eq!(g.obstacles.len(), INITIAL_OBSTACLES);
        assert_eq!(g.best, 7);
        assert!(!g.snake.iter().any(|&p| p == g.food));
        assert!(!g.obstacles.contains(&g.food));
        for &o in &g.obstacles {
            assert!(!g.snake.contains(&o));
        }
    }

    #[test]
    fn start_and_move_up() {
        let mut g = started(1);
        let head = g.snake[0];
        g.queue_direction(Direction::Up);
        g.step();
        assert_eq!(g.snake[0], (head.0, head.1 - 1));
        assert_eq!(g.direction, Direction::Up);
    }

    #[test]
    fn reverse_direction_is_ignored() {
        let mut g = started(2);
        let head = g.snake[0];
        g.queue_direction(Direction::Left);
        g.step();
        assert_eq!(g.snake[0], (head.0 + 1, head.1));
        assert_eq!(g.direction, Direction::Right);
    }

    #[test]
    fn two_quick_turns_are_queued() {
        let mut g = started(3);
        let head = g.snake[0];
        g.queue_direction(Direction::Up);
        g.queue_direction(Direction::Left);
        g.step();
        assert_eq!(g.snake[0], (head.0, head.1 - 1));
        g.step();
        assert_eq!(g.snake[0], (head.0 - 1, head.1 - 1));
    }

    #[test]
    fn eating_grows_and_scores() {
        let mut g = started(4);
        let head = g.snake[0];
        g.food = (head.0 + 1, head.1);
        g.step();
        assert_eq!(g.score, 1);
        assert_eq!(g.snake.len(), INITIAL_LEN + 1);
        assert_eq!(g.best, 1);
        assert_eq!(g.snake[0], (head.0 + 1, head.1));
        assert_ne!(g.food, g.snake[0]);
    }

    #[test]
    fn wall_collision_game_over() {
        let mut g = started(5);
        // Move right until hitting the wall.
        g.obstacles.clear();
        while g.phase == Phase::Playing {
            g.food = (0, 0);
            g.step();
        }
        assert_eq!(g.phase, Phase::GameOver);
        assert_eq!(g.snake[0].0, COLS - 1);
    }

    #[test]
    fn obstacle_collision_game_over() {
        let mut g = started(6);
        let head = g.snake[0];
        g.obstacles.clear();
        g.obstacles.push((head.0 + 1, head.1));
        g.step();
        assert_eq!(g.phase, Phase::GameOver);
    }

    #[test]
    fn pause_and_resume() {
        let mut g = started(7);
        g.primary_action();
        assert_eq!(g.phase, Phase::Paused);
        g.update(10_000);
        assert_eq!(g.snake.len(), INITIAL_LEN);
        g.primary_action();
        assert_eq!(g.phase, Phase::Playing);
    }

    #[test]
    fn restart_resets_game() {
        let mut g = started(8);
        g.food = (g.snake[0].0 + 1, g.snake[0].1);
        g.step();
        assert_eq!(g.score, 1);
        g.phase = Phase::GameOver;
        g.primary_action();
        assert_eq!(g.phase, Phase::Playing);
        assert_eq!(g.score, 0);
        assert_eq!(g.snake.len(), INITIAL_LEN);
        assert_eq!(g.obstacles.len(), INITIAL_OBSTACLES);
        assert_eq!(g.best, 1);
    }

    #[test]
    fn speed_increases_but_is_bounded() {
        let mut g = started(9);
        for _ in 0..20 {
            g.phase = Phase::Playing;
            g.obstacles.clear();
            g.direction = Direction::Right;
            g.snake.clear();
            for i in 0..INITIAL_LEN {
                g.snake.push_back((8 - i as i32, 8));
            }
            g.food = (9, 8);
            g.step();
        }
        assert!(g.tick_ms >= MIN_TICK_MS);
        assert_eq!(g.tick_ms, MIN_TICK_MS);
    }
}
