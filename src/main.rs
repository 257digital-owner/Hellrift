//! HELLRIFT - an original isometric-ARPG vertical slice in Rust.
//!
//! Systems cloned (mechanics, not IP): isometric camera feel, click/WASD move,
//! primary attack + 4 cooldown skills + Ultimate meter, potion charges,
//! health orbs, elites/bosses, rarity loot, XP/levels, escalating Rift waves.
//! No Blizzard names, art, audio, or assets are used.
//!
//! Run: cargo run --release
//! Controls are in README.md. Architecture notes for Claude are in CLAUDE.md.

mod actors;
mod art;
mod combat;
mod dungeon;
mod enemy;
mod fx;
mod game;
mod hud;
mod loot;
mod player;
mod props;
mod rng;
mod skills;
mod touch;
mod zones;

use macroquad::prelude::*;

use actors::Pose;
use art::{alpha, centered_text, glow, shadow_text, Art};
use dungeon::{Lights, View};
use game::{Game, WORLD};
use player::{class_def, Class, CLASSES};

fn window_conf() -> Conf {
    Conf {
        window_title: "HELLRIFT".to_owned(),
        window_width: 1280,
        window_height: 720,
        high_dpi: true,
        sample_count: 4, // smooths the edges of the shapes
        ..Default::default()
    }
}

/// The dungeon behind the class cards.
fn menu_backdrop(art: &Art, time: f32) {
    let view = View::new(vec2(WORLD / 2.0, WORLD / 2.0), time);
    let mut lights = Lights::default();
    lights.add(view.cam, Color::new(0.55, 0.40, 0.30, 1.0), 560.0);
    dungeon::light_scene(&view, &mut lights);
    dungeon::floor(art, &view, &lights);
    dungeon::rune_circles(&view);
    dungeon::debris(&view, &lights);
    dungeon::water(&view, &lights, &[]);
    dungeon::floor_fixtures(&view, &lights);
    dungeon::atmosphere(&view);
}

fn draw_menu(art: &Art) -> Option<Class> {
    // A tap arrives as a mouse click as well, so the cards need nothing extra for phones.
    clear_background(Color::new(0.05, 0.03, 0.07, 1.0));
    let (sw, sh) = (screen_width(), screen_height());
    let time = get_time() as f32;
    menu_backdrop(art, time);
    draw_rectangle(0.0, 0.0, sw, sh, Color::new(0.03, 0.0, 0.08, 0.38));

    let title = sw / 2.0 - 150.0;
    glow(vec2(sw / 2.0, 92.0), 340.0, 96.0, Color::new(1.0, 0.36, 0.05, 0.55));
    for n in 0..9u32 {
        let x = title + 20.0 + n as f32 * 34.0;
        dungeon::flame(vec2(x, 104.0), 11.0, time, n * 37, Color::new(1.0, 0.30, 0.02, 0.55), Color::new(1.0, 0.75, 0.20, 0.55));
    }
    draw_text("HELLRIFT", title + 6.0, 116.0, 84.0, Color::new(0.0, 0.0, 0.0, 0.9));
    draw_text("HELLRIFT", title, 112.0, 84.0, Color::new(0.55, 0.03, 0.02, 1.0));
    draw_text("HELLRIFT", title, 108.0, 84.0, Color::new(1.0, 0.82, 0.30, 1.0));
    centered_text("An original ARPG slice - choose your class (tap, click or keys 1-6)",
        sw / 2.0, 150.0, 24.0, WHITE);

    let card_w = 185.0;
    let start_x = sw / 2.0 - card_w * 3.0;
    let y = sh / 2.0 - 130.0;
    let mouse = mouse_position();
    for (i, class) in CLASSES.iter().enumerate() {
        let d = class_def(*class);
        let x = start_x + i as f32 * card_w;
        let hovered = mouse.0 > x + 6.0 && mouse.0 < x + card_w - 6.0
            && mouse.1 > y && mouse.1 < y + 260.0;
        let edge = if hovered { GOLD } else { Color::new(0.58, 0.40, 0.18, 1.0) };
        hud::panel(x + 8.0, y, card_w - 16.0, 260.0, edge);
        let stand = vec2(x + card_w / 2.0 - 4.0, y + 104.0);
        glow(stand + vec2(0.0, -40.0), 76.0, 70.0, alpha(d.color, if hovered { 0.75 } else { 0.42 }));
        actors::shadow(stand, 26.0, 8.0);
        let pose = Pose {
            look: vec2(1.0, 0.0),
            walk: time * 7.0,
            moving: hovered,
            swing: 0.0,
            step: 0,
            time: time + i as f32,
        };
        actors::hero(*class, stand, 1.05, [1.0, 0.96, 1.0], pose);
        shadow_text(&format!("{}. {}", i + 1, d.name), x + 16.0, y + 130.0, 22.0, WHITE);
        shadow_text(&format!("HP {:.0}  DMG {:.0}", d.hp, d.damage), x + 16.0, y + 158.0, 17.0, LIGHTGRAY);
        shadow_text(if d.melee { "Melee" } else { "Ranged" }, x + 16.0, y + 180.0, 17.0, LIGHTGRAY);
        shadow_text(d.primary, x + 16.0, y + 208.0, 16.0, GOLD);
        shadow_text(d.skills[3], x + 16.0, y + 230.0, 15.0, Color::new(0.8, 0.8, 0.85, 1.0));

        let key = match i {
            0 => KeyCode::Key1, 1 => KeyCode::Key2, 2 => KeyCode::Key3,
            3 => KeyCode::Key4, 4 => KeyCode::Key5, _ => KeyCode::Key6,
        };
        if is_key_pressed(key) || (hovered && is_mouse_button_pressed(MouseButton::Left)) {
            return Some(*class);
        }
    }
    centered_text("WASD / Right-click: move    Hold LMB: attack    Q E R F: skills    Space: Ultimate    H: potion",
        sw / 2.0, sh - 70.0, 21.0, Color::new(0.82, 0.80, 0.90, 1.0));
    centered_text("On a phone: the left thumb moves, the right thumb fights",
        sw / 2.0, sh - 40.0, 21.0, Color::new(0.82, 0.80, 0.90, 1.0));
    None
}

#[macroquad::main(window_conf)]
async fn main() {
    rand::srand(0x4845_4c4c); // deterministic-ish start; remove for true randomness per run
    let art = Art::new();
    let mut game: Option<Game> = None;
    let mut fingers = touch::Tracker::default();

    loop {
        // Read every frame, menu included, so a finger is only "new" once.
        let mut thumbs = fingers.read();
        match &mut game {
            None => {
                if let Some(class) = draw_menu(&art) {
                    game = Some(Game::new(class));
                }
            }
            Some(g) => {
                if g.paused && thumbs.tap.is_some() {
                    g.paused = false;
                    // The tap that resumes must not also press what is under it.
                    thumbs.pressed = [false; touch::BUTTONS];
                } else if (is_key_pressed(KeyCode::P) || thumbs.pressed[touch::PAUSE]) && !g.dead {
                    g.paused = !g.paused;
                }
                let tapped = |which: usize| {
                    let area = touch::death_button(which, screen_width(), screen_height());
                    thumbs.tap.is_some_and(|at| area.contains(at))
                };
                if g.dead && (is_key_pressed(KeyCode::Enter) || tapped(0)) {
                    let class = g.player.class;
                    *g = Game::new(class);
                } else if g.dead && (is_key_pressed(KeyCode::Escape) || tapped(1)) {
                    game = None;
                } else {
                    g.thumbs = thumbs;
                    let dt = get_frame_time().min(1.0 / 30.0);
                    g.update(dt);
                    g.draw(&art);
                }
            }
        }
        next_frame().await;
    }
}
