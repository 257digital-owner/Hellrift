//! Everything written or drawn on the screen for the fight: life, buttons, banners and numbers.

use bevy::{prelude::*, ui::UiScale};

use crate::battle::{Battle, LAPSE, Phase, ROLL as ROLLS, WAVES};
use crate::hero::{Player, TALL};
use crate::heroes::{Beat, HEROES};
use crate::pad::{BLESS, BLOCK, DRINK, FATAL, ROLL, SKILL, STRIKE, ULT, put, round, words};
use crate::picture;

const GOLD: Color = Color::srgb(0.95, 0.76, 0.36);
const NIGHT: Color = Color::srgba(0.05, 0.03, 0.09, 0.82);
/// How long a number floats.
const FLOATS: f32 = 0.85;

struct Number {
    at: Vec3,
    words: String,
    color: Color,
    great: bool,
    age: f32,
}

/// What is to be told, collected as it happens.
#[derive(Resource, Default)]
pub struct News {
    banner: String,
    left: f32,
    numbers: Vec<Number>,
    /// The name of what was just done, and how long it stays.
    called: (&'static str, f32),
    on_hero: Vec<(String, Color)>,
    /// 1 when the hero has just been hurt, falling to 0.
    pub hurt: f32,
}

impl News {
    pub fn say(&mut self, words: String, secs: f32) {
        (self.banner, self.left) = (words, secs);
    }
    pub fn call(&mut self, words: &'static str) {
        self.called = (words, 1.2);
    }
    pub fn number(&mut self, at: Vec3, words: String, color: Color, great: bool) {
        if self.numbers.len() >= NUMBERS {
            self.numbers.remove(0);
        }
        self.numbers.push(Number { at, words, color, great, age: 0.0 });
    }
    pub fn number_on_hero(&mut self, words: String, color: Color) {
        self.on_hero.push((words, color));
    }
}

const NUMBERS: usize = 12;
const BARS: usize = 7;
/// How wide the life of a foe is at its fullest.
const BAR: f32 = 54.0;

#[derive(Component)]
pub enum Part {
    Life,
    LifeWords,
    Banner,
    Task,
    Boss,
    BossLife,
    BossName,
    /// The dark lid over a button that is not ready, and which button.
    Lid(u8),
    /// The rim of a button that glows when it is ready: the Ultimate, then the Fatal Blow.
    Rim(u8),
    Called,
    Chain,
    Drinks,
    Blood,
}
/// The button of the blessing that is next, its picture, and how many are left.
#[derive(Component)]
pub struct Kept;
#[derive(Component)]
pub struct KeptPicture;
#[derive(Component)]
pub struct KeptWords;
#[derive(Component)]
pub struct Float(usize);
#[derive(Component)]
pub struct Bar(usize);
#[derive(Component)]
pub struct BarLife(usize);

fn strip(left: Val, top: f32, wide: f32, high: f32) -> Node {
    Node { position_type: PositionType::Absolute, left, top: px(top), width: px(wide), height: px(high), border: UiRect::all(px(1.5)), ..default() }
}

/// Room left above the top row, where a phone lays its clock and signal over the page.
const TOP: f32 = 20.0;

/// A line of words across the middle of the screen.
fn line(top: f32) -> Node {
    Node { position_type: PositionType::Absolute, left: px(0), right: px(0), top: px(top), justify_content: JustifyContent::Center, ..default() }
}

pub fn lay_out(mut commands: Commands, mut images: ResMut<Assets<Image>>) {
    let icons = images.add(picture::read(include_bytes!("../art/icons.jpg"), true));
    let fill = |c: Color| (Node { width: percent(100), height: percent(100), ..default() }, BackgroundColor(c));
    // The hurt flash, under everything else.
    commands.spawn((Part::Blood, Node { position_type: PositionType::Absolute, left: px(0), top: px(0), width: percent(100), height: percent(100), ..default() }, BackgroundColor(Color::srgba(0.7, 0.0, 0.0, 0.0)), GlobalZIndex(-1)));
    commands.spawn((strip(px(16), TOP + 16.0, 210.0, 18.0), BorderColor::all(GOLD), BackgroundColor(NIGHT), children![(fill(Color::srgb(0.78, 0.10, 0.12)), Part::Life)]));
    commands.spawn((Part::LifeWords, Text::new(""), words(14.0), TextColor(Color::WHITE), TextShadow::default(), Node { position_type: PositionType::Absolute, left: px(22), top: px(TOP + 16.0), ..default() }));
    commands.spawn((line(TOP + 12.0), children![(Part::Task, Text::new(""), words(17.0), TextColor(GOLD), TextShadow::default())]));
    commands.spawn((line(116.0), children![(Part::Banner, Text::new(""), words(34.0), TextColor(GOLD), TextShadow::default())]));
    commands.spawn((
        Part::Boss,
        Node { flex_direction: FlexDirection::Column, align_items: AlignItems::Center, row_gap: px(3), ..line(TOP + 10.0) },
        Visibility::Hidden,
        children![
            (Part::BossName, Text::new(crate::gate::current().map_or("THE RIFT WARDEN", |g| g.guardian)), words(18.0), TextColor(GOLD), TextShadow::default()),
            (Node { width: px(330), height: px(13), border: UiRect::all(px(1.5)), ..default() }, BorderColor::all(GOLD), BackgroundColor(NIGHT), children![(fill(Color::srgb(0.72, 0.16, 0.86)), Part::BossLife)]),
        ],
    ));
    // The round buttons, each with its picture.
    // Each with its place among the pictures.
    let who = &HEROES[crate::heroes::chosen().who];
    let main = if !who.melee { 18 } else if who.combo[2] == Beat::Spin { 17 } else { 0 };
    let buttons = [(STRIKE, 0), (ROLL, 1), (ULT, 2), (DRINK, 3), (BLOCK, 4), (SKILL[0], 5), (SKILL[1], 6), (SKILL[2], 7), (SKILL[3], 8), (FATAL, 9)];
    for (b, i) in buttons {
        let node = Node { right: px(b.x - b.z / 2.0), bottom: px(b.y - b.z / 2.0), overflow: Overflow::clip(), ..round(b.z) };
        let mut e = commands.spawn((node, BorderColor::all(GOLD), BackgroundColor(NIGHT)));
        if i == 2 || i == 9 {
            e.insert(Part::Rim(u8::from(i == 9)));
        }
        // Each skill is shown by what it does.
        let shown = match i {
            0 => main,
            5..=8 => who.skills[usize::from(i) - 5].3.icon(),
            _ => usize::from(i),
        };
        let picture = ImageNode { image: icons.clone(), rect: Some(Rect::new(160.0 * shown as f32, 0.0, 160.0 * (shown + 1) as f32, 160.0)), ..default() };
        e.with_child((picture, Node { width: percent(100), height: percent(100), border_radius: BorderRadius::MAX, ..default() }));
        if i > 0 {
            // What is still to wait for lies over the picture as a dark lid.
            e.with_child((Part::Lid(i), Node { position_type: PositionType::Absolute, left: px(0), right: px(0), top: px(0), height: percent(0), ..default() }, BackgroundColor(Color::srgba(0.0, 0.0, 0.03, 0.72))));
        }
        if i == 3 {
            let at = Node { position_type: PositionType::Absolute, right: px(b.x - b.z / 2.0 - 2.0), bottom: px(b.y + b.z / 2.0 - 18.0), ..default() };
            commands.spawn((Part::Drinks, at, Text::new("3"), words(17.0), TextColor(Color::WHITE), TextShadow::default()));
        }
    }
    let corner = |b: Vec3| Node { right: px(b.x - b.z / 2.0), bottom: px(b.y - b.z / 2.0), overflow: Overflow::clip(), ..round(b.z) };
    commands.spawn((Kept, corner(BLESS), BorderColor::all(GOLD), BackgroundColor(NIGHT), Visibility::Hidden)).with_child((
        KeptPicture,
        ImageNode { image: icons.clone(), rect: Some(blessing_at(0)), ..default() },
        Node { width: percent(100), height: percent(100), border_radius: BorderRadius::MAX, ..default() },
    ));
    let at = Node { position_type: PositionType::Absolute, right: px(BLESS.x - BLESS.z / 2.0 - 2.0), bottom: px(BLESS.y + BLESS.z / 2.0 - 18.0), ..default() };
    commands.spawn((KeptWords, at, Text::new(""), words(17.0), TextColor(Color::WHITE), TextShadow::default()));
    commands.spawn((line(292.0), children![(Part::Called, Text::new(""), words(16.0), TextColor(Color::WHITE), TextShadow::default())]));
    commands.spawn((Part::Chain, Text::new(""), words(19.0), TextColor(GOLD), TextShadow::default(), Node { position_type: PositionType::Absolute, left: px(16), top: px(150), ..default() }));
    for i in 0..BARS {
        let bar = Node { position_type: PositionType::Absolute, width: px(BAR + 4.0), height: px(9), ..default() };
        let life = Node { position_type: PositionType::Absolute, left: px(2), top: px(2), width: px(BAR), height: px(5), ..default() };
        commands.spawn((Bar(i), bar, BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.85)), Visibility::Hidden, children![(BarLife(i), life, BackgroundColor(Color::srgb(1.0, 0.26, 0.14)))]));
    }
    for i in 0..NUMBERS {
        commands.spawn((Float(i), Text::new(""), words(20.0), TextColor(Color::WHITE), TextShadow::default(), Node { position_type: PositionType::Absolute, ..default() }, Visibility::Hidden));
    }
}

/// The picture of a blessing, after the nineteen others.
fn blessing_at(b: usize) -> Rect {
    let x = 160.0 * (19 + b) as f32;
    Rect::new(x, 0.0, x + 160.0, 160.0)
}

/// Shows the blessing that is next, for as long as there is one.
pub fn blessing(
    battle: Res<Battle>,
    time: Res<Time>,
    mut button: Single<(&mut Visibility, &mut BorderColor), With<Kept>>,
    mut picture: Single<&mut ImageNode, With<KeptPicture>>,
    mut count: Single<&mut Text, With<KeptWords>>,
) {
    let next = battle.held.first();
    button.0.set_if_neq(if next.is_some() { Visibility::Inherited } else { Visibility::Hidden });
    let k = if battle.fighting() { 0.35 + 0.35 * (time.elapsed_secs() * 3.0).sin() } else { 0.0 };
    button.1.set_if_neq(BorderColor::all(GOLD.mix(&Color::WHITE, k)));
    if let Some(b) = next {
        let rect = Some(blessing_at(*b as usize));
        if picture.rect != rect {
            picture.rect = rect;
        }
    }
    let words = if battle.held.is_empty() { String::new() } else { battle.held.len().to_string() };
    set(&mut count, &words);
}

fn wide(node: &mut Mut<Node>, to: Val) {
    if node.width != to {
        node.width = to;
    }
}
fn high(node: &mut Mut<Node>, to: Val) {
    if node.height != to {
        node.height = to;
    }
}
fn set(text: &mut Mut<Text>, words: &str) {
    if text.0 != words {
        words.clone_into(&mut text.0);
    }
}

pub fn show(
    battle: Res<Battle>,
    pad: Res<crate::pad::Pad>,
    time: Res<Time>,
    mut news: ResMut<News>,
    mut parts: Query<(&Part, Option<&mut Text>, Option<&mut Node>, Option<&mut TextColor>, Option<&mut BackgroundColor>, Option<&mut BorderColor>, Option<&mut Visibility>)>,
) {
    let dt = time.delta_secs();
    news.left = (news.left - dt).max(0.0);
    news.hurt = (news.hurt - dt * 2.4).max(0.0);
    news.called.1 = (news.called.1 - dt).max(0.0);
    let warden = battle.warden();
    for (part, text, node, color, back, rim, seen) in &mut parts {
        match (part, text, node) {
            (Part::Life, _, Some(mut n)) => wide(&mut n, percent((battle.life / battle.most * 200.0).round() / 2.0)),
            (Part::BossLife, _, Some(mut n)) => wide(&mut n, percent(warden.map_or(0.0, |w| ((w.life / w.most).max(0.0) * 400.0).round() / 4.0))),
            (Part::Lid(i), _, Some(mut n)) => {
                let a = &battle.arts;
                // The share of each button still to wait.
                let wait = match i {
                    1 => battle.roll_rest / (ROLLS + 0.75),
                    2 => 1.0 - a.ult / 100.0,
                    3 => a.potion / 8.0,
                    4 => 1.0 - a.guard_share(),
                    5..=8 => a.cools[usize::from(*i) - 5] / battle.who.skills[usize::from(*i) - 5].1,
                    _ => 1.0 - a.charge / 100.0,
                };
                high(&mut n, percent((wait.clamp(0.0, 1.0) * 50.0).round() * 2.0));
            }
            (Part::Rim(which), ..) => {
                if let Some(mut rim) = rim {
                    let full = if *which == 0 { battle.arts.ult } else { battle.arts.charge } >= 100.0;
                    let k = if full { 0.6 + 0.4 * (time.elapsed_secs() * 6.0).sin() } else { 0.0 };
                    rim.set_if_neq(BorderColor::all(GOLD.mix(&Color::WHITE, k)));
                }
            }
            (Part::Blood, ..) => {
                if let Some(mut back) = back {
                    let faint = if battle.fighting() && battle.life < battle.most * 0.3 { 0.10 + 0.04 * (time.elapsed_secs() * 5.0).sin() } else { 0.0 };
                    let lost = if battle.phase == Phase::Lost { 0.28 } else { 0.0 };
                    back.set_if_neq(BackgroundColor(Color::srgba(0.6, 0.0, 0.02, (news.hurt * 0.30).max(faint).max(lost))));
                }
            }
            (Part::Boss, ..) => {
                if let Some(mut seen) = seen {
                    seen.set_if_neq(if warden.is_some() && battle.phase == Phase::Fight { Visibility::Inherited } else { Visibility::Hidden });
                }
            }
            (Part::LifeWords, Some(mut t), _) => set(&mut t, &format!("{:.0} / {:.0}", battle.life.ceil(), battle.most)),
            (Part::Drinks, Some(mut t), _) => set(&mut t, &battle.drinks.to_string()),
            (Part::Task, Some(mut t), _) => {
                let words = match battle.phase {
                    Phase::Calm if pad.touched => "Tap the big button to open the Rift".to_owned(),
                    Phase::Calm => "Press J or the big button to open the Rift".to_owned(),
                    Phase::Fight if warden.is_none() => format!("Wave {} of {WAVES}     {} fallen", battle.wave, battle.kills),
                    Phase::Rest(left) => format!("The next wave in {:.0}", left.ceil()),
                    Phase::Won if battle.ended > 1.6 && crate::gate::level().is_some_and(|n| n + 1 < crate::gate::GATES.len()) => "Tap the big button for the next level".to_owned(),
                    Phase::Won if battle.ended > 1.6 && crate::gate::level().is_some() => "The Painted Gate is won. Tap the big button to go home".to_owned(),
                    Phase::Won if battle.ended > 1.6 => "Tap the big button to face a harder Rift".to_owned(),
                    Phase::Lost if battle.ended > 1.6 => format!("Tap the big button to rise again at wave {}", battle.wave),
                    _ => String::new(),
                };
                set(&mut t, &words);
            }
            (Part::Called, Some(mut t), _) => set(&mut t, if news.called.1 > 0.0 { news.called.0 } else { "" }),
            (Part::Chain, Some(mut t), _) => {
                let a = &battle.arts;
                let words = if a.chain >= 3 && a.chain_left > 0.0 && a.chain_left <= LAPSE { format!("{} COMBO", a.chain) } else { String::new() };
                set(&mut t, &words);
            }
            (Part::Banner, Some(mut t), _) => {
                set(&mut t, if news.left > 0.0 { &news.banner } else { "" });
                if let Some(mut c) = color {
                    c.set_if_neq(TextColor(GOLD.with_alpha((news.left * 2.0).min(1.0))));
                }
            }
            _ => {}
        }
    }
}

/// Bars over the heads of the hurt, and numbers that float off them.
pub fn float(
    battle: Res<Battle>,
    time: Res<Time>,
    scale: Res<UiScale>,
    player: Single<&Player>,
    camera: Single<(&Camera, &Transform)>,
    mut news: ResMut<News>,
    mut bars: Query<(&Bar, &mut Node, &mut Visibility), (Without<Float>, Without<BarLife>)>,
    mut fills: Query<(&BarLife, &mut Node), (Without<Float>, Without<Bar>)>,
    mut floats: Query<(&Float, &mut Text, &mut TextColor, &mut TextFont, &mut Node, &mut Visibility), Without<Bar>>,
) {
    let dt = time.delta_secs().min(0.05);
    let (camera, eye) = *camera;
    let eye = GlobalTransform::from(*eye);
    let place = |at: Vec3| camera.world_to_viewport(&eye, at).ok().map(|p| p / scale.0.max(0.01));
    let head = player.at + Vec3::Y * (TALL + 0.1);
    for (words, color) in std::mem::take(&mut news.on_hero) {
        news.number(head, words, color, false);
    }
    news.numbers.retain_mut(|n| {
        n.age += dt;
        n.at.y += dt * 1.1;
        n.age < FLOATS
    });
    let hurt: Vec<_> = battle.foes.iter().filter(|f| f.up() && f.life < f.most && f.kind != crate::battle::Kind::Warden).take(BARS).collect();
    for (bar, mut node, mut seen) in &mut bars {
        let at = hurt.get(bar.0).and_then(|f| place(vec3(f.at.x, (TALL + 0.28) * f.kind.nature().size, f.at.y)));
        seen.set_if_neq(if at.is_some() { Visibility::Inherited } else { Visibility::Hidden });
        if let Some(p) = at {
            put(&mut node, p - vec2(BAR / 2.0 + 2.0, 0.0));
        }
    }
    for (bar, mut node) in &mut fills {
        if let Some(f) = hurt.get(bar.0) {
            wide(&mut node, px((BAR * (f.life / f.most).max(0.0)).round()));
        }
    }
    for (slot, mut text, mut color, mut font, mut node, mut seen) in &mut floats {
        let n = news.numbers.get(slot.0);
        let at = n.and_then(|n| place(n.at));
        seen.set_if_neq(if at.is_some() { Visibility::Inherited } else { Visibility::Hidden });
        if let (Some(n), Some(p)) = (n, at) {
            set(&mut text, &n.words);
            color.0 = n.color.with_alpha(((FLOATS - n.age) * 3.0).min(1.0));
            let size = FontSize::Px(if n.great { 28.0 } else { 20.0 });
            if font.font_size != size {
                font.font_size = size;
            }
            put(&mut node, p - vec2(6.0 * n.words.len() as f32, 14.0));
        }
    }
}
