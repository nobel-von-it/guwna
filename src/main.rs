#![allow(clippy::type_complexity)]

use rand::Rng;
use std::hint::unreachable_unchecked;

use avian2d::prelude::*;
use bevy::{
    audio::Volume,
    log::{self, LogPlugin},
    prelude::*,
    window::WindowResolution,
};

const NORMAL_BUTTON: Color = Color::srgb(0.10, 0.10, 0.12);
const HOVERED_BUTTON: Color = Color::srgb(0.22, 0.22, 0.28);
const PRESSED_BUTTON: Color = Color::srgb(0.45, 0.75, 0.45);

const BACKGROUND_COLOR: Color = Color::srgb(0.05, 0.05, 0.07);

const LEVEL_1_WIDTH: u32 = 500;
const LEVEL_1_HEIGHT: u32 = 500;

const TILE_SIZE: u32 = 16;
const TILE_SCALE: f32 = 3.;

const CAMERA_LEFT_BOUND: f32 = 0.;
const CAMERA_RIGHT_BOUND: f32 = LEVEL_1_WIDTH as f32 * (TILE_SCALE * TILE_SIZE as f32);
const CAMERA_TOP_BOUND: f32 = LEVEL_1_HEIGHT as f32 * (TILE_SCALE * TILE_SIZE as f32);
const CAMERA_BOTTOM_BOUND: f32 = 0.;

const CAMERA_SCALE_MIN: f32 = 1.;
const CAMERA_SCALE_MAX: f32 = 3.;
const CAMERA_SCALE_STEP: f32 = 1.02;

const SPAWN_RADIUS_LR: f32 = TILE_SCALE * TILE_SIZE as f32 * 10.;
const SPAWN_RADIUS_TB: f32 = TILE_SCALE * TILE_SIZE as f32 * 7.;
const ENEMY_PER_WAVE: u32 = 10;

const PLAYER_SPRITE_SCALE: f32 = 4.;
const PLAYER_SPRITE_SIZE: u32 = 16;
const PLAYER_SPEED: f32 = 200.;
const PLAYER_COLLIDER_RADIUS: f32 = 3.5;
const PLAYER_COLLISION_LAYER: u32 = 0;
const PLAYER_PICKUP_COLLIDER_RADIUS: f32 = PLAYER_COLLIDER_RADIUS * 5.;
const PLAYER_PICKUP_COLLISION_LAYER: u32 = 1;

const CHICKEN_SPEED: f32 = 100.;
const CHICKEN_COLLIDER_RADIUS: f32 = 3.;
const CHICKEN_COLLISION_LAYER: u32 = 2;

const BULLET_COLLIDER_RADIUS: f32 = 0.5;
const BULLET_COLLISION_LAYER: u32 = 3;

const EXP_MAGNET_SPEED: f32 = 500.;
const EXP_COLLIDER_RADIUS: f32 = 1.;
const EXP_COLLISION_LAYER: u32 = 4;

const LEVELING_X: f32 = 0.26;
const LEVELING_BASE: f32 = 5.;
const LEVELING_QUAD_FACTOR: f32 = 0.8;

#[derive(Resource)]
struct MusicPlayer {
    track_list: Vec<Handle<AudioSource>>,
}
impl MusicPlayer {
    fn new(track_list: Vec<Handle<AudioSource>>) -> Self {
        Self { track_list }
    }
}

#[derive(Resource)]
struct LevelBounds {
    left: f32,
    right: f32,
    top: f32,
    bottom: f32,
}

#[derive(States, Default, Clone, PartialEq, Eq, Hash, Debug)]
enum GameState {
    #[default]
    Menu,
    Game,
}

#[derive(Component, Clone, PartialEq, Eq, Hash, Debug)]
enum MainMenuButton {
    StartGame,
    Settings,
    Achievments,
    Exit,
}

#[derive(Component)]
struct Player;

#[derive(Component)]
struct PlayerLevel {
    level: u32,
    total_exp: u64,
    current_exp: u64,
    exp_to_next_level: u64,
}
impl PlayerLevel {
    fn start() -> Self {
        Self {
            level: 1,
            total_exp: 0,
            current_exp: 0,
            exp_to_next_level: 5,
        }
    }
    fn calc_exp_to_next(&self, base: f32, quad_factor: f32) -> u64 {
        let lvl = self.level as f32;
        (base * lvl + quad_factor * lvl * lvl).round() as u64
    }
    fn try_to_next(&mut self, base: Option<f32>, quad_factor: Option<f32>) {
        while self.current_exp >= self.exp_to_next_level {
            self.current_exp -= self.exp_to_next_level;
            self.level += 1;
            self.exp_to_next_level = self.calc_exp_to_next(
                base.unwrap_or(LEVELING_BASE),
                quad_factor.unwrap_or(LEVELING_QUAD_FACTOR),
            )
        }
    }
    fn add(&mut self, val: u64, base: Option<f32>, quad_factor: Option<f32>) {
        self.total_exp += val;
        self.current_exp += val;
        self.try_to_next(base, quad_factor);
    }
}

#[derive(Component)]
struct RangeWeapon {
    fire_timer: Timer,
    damage: f32,
    projectile_speed: f32,
    range: f32,
}

#[derive(Component)]
struct Projectile {
    onwer: Entity,
    damage: f32,
}

#[derive(Component, Deref, DerefMut)]
struct ProjectileLifetime(Timer);

#[derive(Component)]
struct Health {
    current: f32,
    max: f32,
}

#[derive(Component, Default, Clone)]
struct AnimationIndices {
    first: usize,
    last: usize,
}

#[derive(Component, Deref, DerefMut)]
struct AnimationTimer(Timer);

#[derive(Component)]
struct Spawner;

#[derive(Component, Deref, DerefMut)]
struct SpawnTimer(Timer);

#[derive(Component)]
struct Chicken;

#[derive(Component)]
struct Damage {
    damage: f32,
}

#[derive(Component)]
struct Experience(u32);

#[derive(Component)]
struct MagnetPull;

#[derive(Component)]
struct EnemySensor;

#[derive(Component)]
struct ExpSensor;

fn main() {
    App::new()
        .add_plugins((
            DefaultPlugins
                .set(WindowPlugin {
                    primary_window: Some(Window {
                        present_mode: bevy::window::PresentMode::Fifo,
                        title: "GUWNA".to_string(),
                        resolution: WindowResolution::new(1280, 720),
                        ..default()
                    }),
                    ..default()
                })
                .set(ImagePlugin::default_nearest())
                .set(LogPlugin {
                    level: log::Level::INFO,
                    ..default()
                }),
            PhysicsPlugins::default(),
            PhysicsDebugPlugin,
        ))
        .insert_resource(ClearColor(BACKGROUND_COLOR))
        .init_state::<GameState>()
        .add_systems(Update, button_menu_system.run_if(in_state(GameState::Menu)))
        .add_systems(
            OnEnter(GameState::Game),
            (
                clean_menu,
                (setup_player, setup_map, setup_top_ui, setup_game_camera).after(clean_menu),
            ),
        )
        .add_systems(
            OnEnter(GameState::Menu),
            (clean_game, setup_menu.after(clean_game)),
        )
        .add_systems(
            Update,
            (
                animate_sprite,
                player_movement,
                chicken_movement,
                chicken_spawner,
                shooting_system,
                shooting_damage_system.after(shooting_system),
                check_projectile_lifetime.after(shooting_system),
                camera_follow,
                camera_zoom_handle,
                update_top_ui
                    .after(player_movement)
                    .after(camera_zoom_handle),
                check_pickup_collisions,
                // pickup_stay_system.after(check_pickup_collisions),
                pickup_magnet_system.after(check_pickup_collisions),
                pickup_gain_system
                    .after(check_pickup_collisions)
                    .after(pickup_magnet_system),
                player_damage_system,
                player_health_bar_system.after(player_damage_system),
            )
                .run_if(in_state(GameState::Game)),
        )
        // TUI Debug Systems
        .add_systems(Update, (debug_info).run_if(in_state(GameState::Game)))
        .run();
}

fn setup_menu(mut commands: Commands, asset_server: Res<AssetServer>) {
    commands.spawn((Camera2d, Name::new("MainMenuCamera")));

    let font: Handle<Font> = asset_server.load("fonts/unifont-17.0.02.otf");
    commands.spawn((
        Node {
            width: Val::Percent(100.0),
            height: Val::Percent(100.0),
            align_items: AlignItems::Center,
            justify_content: JustifyContent::Center,
            flex_direction: FlexDirection::Column,
            ..default()
        },
        BackgroundColor(BACKGROUND_COLOR),
        Name::new("MainMenu"),
        children![
            menu_button("Начать игру", &font, MainMenuButton::StartGame),
            menu_button("Настройки", &font, MainMenuButton::Settings),
            menu_button("Достижения", &font, MainMenuButton::Achievments),
            menu_button("Выход", &font, MainMenuButton::Exit),
        ],
    ));

    let track1 = asset_server.load("music/ost/menu_ost.ogg");
    let mp = MusicPlayer::new(vec![track1]);
    // commands.insert_resource(mp);

    commands.spawn((
        AudioPlayer(mp.track_list.first().unwrap().clone()),
        PlaybackSettings {
            mode: bevy::audio::PlaybackMode::Loop,
            volume: Volume::Decibels(-10.),
            ..default()
        },
    ));
}

fn menu_button<'a>(
    label: &'a str,
    font: &Handle<Font>,
    main_menu_button: MainMenuButton,
) -> impl Bundle + 'a {
    (
        Button,
        Node {
            width: Val::Px(220.0),
            height: Val::Px(60.0),
            margin: UiRect::all(Val::Px(8.0)),
            border: UiRect::all(Val::Px(3.0)),
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            ..default()
        },
        BorderColor::all(Color::srgb(0.25, 0.25, 0.3)),
        BorderRadius::all(Val::Px(6.0)),
        BackgroundColor(NORMAL_BUTTON),
        main_menu_button,
        children![(
            Text::new(label),
            TextFont {
                font: font.clone(),
                font_size: 28.0,
                ..default()
            },
            TextColor(Color::srgb(0.85, 0.85, 0.85)),
        )],
    )
}

fn button_menu_system(
    mut state: ResMut<NextState<GameState>>,
    mut interaction_query: Query<
        (
            &Interaction,
            &mut BackgroundColor,
            &mut BorderColor,
            &MainMenuButton,
            &Children,
        ),
        (Changed<Interaction>, With<Button>),
    >,
    mut text_color_query: Query<&mut TextColor>,
    mut exit_event: MessageWriter<AppExit>,
) {
    for (interaction, mut color, mut border, mmb, children) in &mut interaction_query {
        let mut text_color = text_color_query.get_mut(children[0]).unwrap();
        match *interaction {
            Interaction::Pressed => {
                *color = PRESSED_BUTTON.into();
                *border = BorderColor::all(Color::srgb(0.4, 0.9, 0.4));

                text_color.0 = Color::srgb(0.0, 0.0, 0.0);

                match mmb {
                    MainMenuButton::StartGame => {
                        state.set(GameState::Game);
                    }
                    MainMenuButton::Exit => {
                        exit_event.write(AppExit::Success);
                    }
                    _ => {}
                }
            }
            Interaction::Hovered => {
                *color = HOVERED_BUTTON.into();
                *border = BorderColor::all(Color::srgb(0.7, 0.7, 0.9));

                text_color.0 = Color::srgb(1.0, 1.0, 1.0);
            }
            Interaction::None => {
                *color = NORMAL_BUTTON.into();
                *border = BorderColor::all(Color::srgb(0.25, 0.25, 0.3));

                text_color.0 = Color::srgb(0.85, 0.85, 0.85);
            }
        }
    }
}

fn clean_menu(mut commands: Commands, main_menu: Query<(Entity, &Name)>) {
    for (e, name) in &main_menu {
        if name.as_str().contains("MainMenu") {
            commands.entity(e).despawn();
        }
    }
}

fn setup_game_camera(mut commands: Commands) {
    commands.spawn((
        Camera2d,
        Name::new("GameCamera"),
        Transform::from_xyz(0., 0., 999.),
    ));
}

fn clean_game(mut commands: Commands, game_query: Query<(Entity, &Name)>) {
    for (e, name) in game_query {
        if name.starts_with("Game") {
            commands.entity(e).despawn();
        }
    }
}

fn setup_map(
    mut commands: Commands,
    asset_server: Res<AssetServer>,
    mut texture_atlas_layouts: ResMut<Assets<TextureAtlasLayout>>,
) {
    let tile_texture = asset_server.load("Sprout Lands - Sprites - Basic pack/Tilesets/Grass.png");
    let tile_layout = TextureAtlasLayout::from_grid(UVec2::splat(TILE_SIZE), 11, 7, None, None);
    let tile_atlas_layout = texture_atlas_layouts.add(tile_layout);

    // 12 - 70%
    // (55 56 57 66 67 68) - 25% (58 59 60 69 70 71) - 5%
    let generate_random_index = || -> usize {
        let mut rng = rand::rng();

        let prob = rng.random_range(0..100);
        match prob {
            0..70 => 12,
            70..95 => {
                let opts = [55, 56, 57, 66, 67, 68];
                opts[rng.random_range(0..opts.len())]
            }
            95..100 => {
                let opts = [58, 59, 60, 69, 70, 71];
                opts[rng.random_range(0..opts.len())]
            }
            _ => unsafe { unreachable_unchecked() },
        }
    };

    let mut tilemap = Vec::new();
    for x in 0..LEVEL_1_WIDTH {
        for y in 0..LEVEL_1_HEIGHT {
            let pos_x = (x as f32) * TILE_SIZE as f32 * TILE_SCALE;
            let pos_y = (y as f32) * TILE_SIZE as f32 * TILE_SCALE;
            tilemap.push((
                Name::new("GameTile"),
                Sprite::from_atlas_image(
                    tile_texture.clone(),
                    TextureAtlas {
                        layout: tile_atlas_layout.clone(),
                        index: generate_random_index(),
                    },
                ),
                Transform::from_xyz(pos_x, pos_y, 0.).with_scale(Vec3::splat(TILE_SCALE + 0.1)),
            ));
        }
    }
    for (_, sprite, transform) in tilemap
        .iter()
        .skip(LEVEL_1_WIDTH as usize / 2)
        .take(LEVEL_1_WIDTH as usize)
    {
        log::debug!(
            "index {} on x[{}] y[{}]",
            sprite.texture_atlas.as_ref().unwrap().index,
            transform.translation.x,
            transform.translation.y
        );
    }
    commands.spawn_batch(tilemap);
    commands.insert_resource(LevelBounds {
        left: CAMERA_LEFT_BOUND,
        right: CAMERA_RIGHT_BOUND,
        top: CAMERA_TOP_BOUND,
        bottom: CAMERA_BOTTOM_BOUND,
    });

    commands.spawn((
        Spawner,
        SpawnTimer(Timer::from_seconds(2., TimerMode::Repeating)),
        Name::new("GameSpawner"),
    ));
}

fn setup_player(
    mut commands: Commands,
    asset_server: Res<AssetServer>,
    mut texture_atlas_layouts: ResMut<Assets<TextureAtlasLayout>>,
) {
    let player_texture = asset_server
        .load("Sprout Lands - Sprites - Basic pack/Characters/Basic Charakter Spritesheet.png");
    let player_layout =
        // TextureAtlasLayout::from_grid(UVec2::splat(16), 4, 4, Some(UVec2::splat(16)), None);
        TextureAtlasLayout::from_grid(UVec2::splat(48), 4, 4, None, None);
    let player_atlas_layout = texture_atlas_layouts.add(player_layout);

    let animation_indices = AnimationIndices::default();

    commands.spawn((
        Player,
        PlayerLevel::start(),
        Health {
            current: 100.,
            max: 100.,
        },
        Name::new("GamePlayer"),
        Sprite::from_atlas_image(
            player_texture,
            TextureAtlas {
                layout: player_atlas_layout,
                index: animation_indices.first,
            },
        ),
        Transform {
            translation: Vec3::new(
                (LEVEL_1_WIDTH as f32 / 2.) * TILE_SCALE * TILE_SIZE as f32,
                (LEVEL_1_HEIGHT as f32 / 2.) * TILE_SCALE * TILE_SIZE as f32,
                1.,
            ),
            scale: Vec3::splat(PLAYER_SPRITE_SCALE),
            ..default()
        },
        animation_indices,
        AnimationTimer(Timer::from_seconds(0.15, TimerMode::Repeating)),
        RigidBody::Kinematic,
        CollisionEventsEnabled,
        children![
            (
                EnemySensor,
                Name::new("EnemySensor"),
                Collider::circle(PLAYER_COLLIDER_RADIUS),
                Sensor,
                CollisionLayers::new(
                    LayerMask(1 << PLAYER_COLLISION_LAYER),
                    LayerMask((1 << CHICKEN_COLLISION_LAYER) | (1 << EXP_COLLISION_LAYER))
                ),
                CollisionEventsEnabled
            ),
            (
                ExpSensor,
                Name::new("ExpSensor"),
                Collider::circle(PLAYER_PICKUP_COLLIDER_RADIUS),
                Sensor,
                CollisionLayers::new(
                    LayerMask(1 << PLAYER_PICKUP_COLLISION_LAYER),
                    LayerMask(1 << EXP_COLLISION_LAYER)
                ),
                CollisionEventsEnabled
            ),
            (
                RangeWeapon {
                    fire_timer: Timer::from_seconds(0.5, TimerMode::Repeating),
                    damage: 7.,
                    projectile_speed: 800.,
                    range: 500.,
                },
                Name::new("pistol")
            ),
            (
                Text::new("HP:"),
                Name::new("player_health_bar"),
                TextFont {
                    font: asset_server.load("fonts/unifont-17.0.02.otf"),
                    font_size: 20.,
                    ..default()
                },
                TextShadow {
                    color: Color::BLACK,
                    offset: Vec2::new(1., 1.)
                },
                Transform::from_xyz(
                    0.,
                    -PLAYER_SPRITE_SCALE * PLAYER_SPRITE_SIZE as f32 / 2.,
                    1.1
                )
            )
        ],
    ));
}

fn setup_top_ui(mut commands: Commands, asset_server: Res<AssetServer>) {
    let font = asset_server.load("fonts/unifont-17.0.02.otf");
    commands.spawn((
        Name::new("GameTopUI"),
        Node {
            top: px(20),
            left: px(20),
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Start,
            flex_direction: FlexDirection::Column,
            ..default()
        },
        children![
            top_ui_text("position:", "pos_ui", &font),
            top_ui_text("zoom:", "zoom_ui", &font),
            top_ui_text("enemies count:", "enemies_count_ui", &font),
            top_ui_text("exp:", "exp_ui", &font)
        ],
    ));
}

fn top_ui_text<'a>(label: &'a str, name: &'a str, font: &Handle<Font>) -> impl Bundle + 'a {
    (
        Text::new(label),
        Name::new(name.to_string()),
        TextFont {
            font: font.clone(),
            font_size: 13.,
            ..default()
        },
        TextShadow {
            color: Color::BLACK,
            offset: Vec2::new(1., 1.),
        },
    )
}

fn update_top_ui(
    top_ui_query: Query<(&Name, &Children), (Without<Button>, With<Node>)>,
    player_position: Single<(&Transform, &PlayerLevel), With<Player>>,
    camera_transform: Single<&Transform, With<Camera2d>>,
    chicken_query: Query<&Transform, (With<Chicken>, Without<Player>)>,
    mut text_query: Query<(&mut Text, &Name)>,
) {
    for (name, children) in top_ui_query {
        if name.as_str() != "GameTopUI" {
            return;
        }

        for child in children {
            let (mut text, child_name) = text_query.get_mut(*child).unwrap();
            match child_name.as_str() {
                "pos_ui" => {
                    text.0 = format!(
                        "position: x[{:.2}] y[{:.2}]",
                        player_position.0.translation.x, player_position.0.translation.y
                    )
                }
                "zoom_ui" => text.0 = format!("zoom: [{:.2}]", camera_transform.scale.x),
                "enemies_count_ui" => {
                    text.0 = format!("enemies count: [{}]", chicken_query.count())
                }
                "exp_ui" => {
                    text.0 = format!(
                        "exp: [{}]/[{}] ({} to next)",
                        player_position.1.level,
                        player_position.1.total_exp,
                        player_position.1.exp_to_next_level
                    )
                }
                _ => {}
            }
        }
    }
}

fn animate_sprite(
    time: Res<Time>,
    // mut player_query: Query<(&AnimationIndices, &mut AnimationTimer, &mut Sprite), With<Player>>,
    // mut chicken_query: Query<(&AnimationIndices, &mut AnimationTimer, &mut Sprite), With<Chiken>>,
    mut animation_query: Query<(&AnimationIndices, &mut AnimationTimer, &mut Sprite)>,
) {
    for (indices, mut timer, mut sprite) in &mut animation_query {
        timer.tick(time.delta());
        if timer.just_finished()
            && let Some(atlas) = &mut sprite.texture_atlas
        {
            atlas.index = if atlas.index >= indices.last || atlas.index < indices.first {
                indices.first
            } else {
                atlas.index + 1
            }
        }
    }
}

fn debug_info(
    sprite_query: Query<(&AnimationIndices, &AnimationTimer, &Sprite), With<Player>>,
    camera: Single<&Transform, With<Camera2d>>,
) {
    for (indices, timer, sprite) in &sprite_query {
        log::debug!("indices: left {}, right {}", indices.first, indices.last);
        log::debug!("timer: {:?}", timer.elapsed());
        if let Some(atlas) = &sprite.texture_atlas {
            log::debug!("sprite: atlas index {}", atlas.index);
        }
    }
    log::debug!("camera scale: {:?}", camera.scale)
}

fn player_movement(
    keyboard: Res<ButtonInput<KeyCode>>,
    mut query: Query<
        (
            &mut LinearVelocity,
            &mut AnimationIndices,
            &mut AnimationTimer,
            &mut Sprite,
        ),
        With<Player>,
    >,
) {
    for (mut velocity, mut indices, mut timer, mut sprite) in &mut query {
        let mut direction = Vec2::ZERO;

        for pressed in keyboard.get_pressed() {
            match *pressed {
                KeyCode::KeyS => {
                    direction.y -= 1.0;
                }
                KeyCode::KeyW => {
                    direction.y += 1.0;
                }
                KeyCode::KeyA => {
                    direction.x -= 1.0;
                }
                KeyCode::KeyD => {
                    direction.x += 1.0;
                }
                _ => {}
            }
        }

        if direction.length() > 0.0 {
            let normalized = direction.normalize();
            *velocity = LinearVelocity(normalized * PLAYER_SPEED);
            if normalized.x.abs() > normalized.y.abs() {
                if normalized.x > 0. {
                    indices.first = 12;
                } else {
                    indices.first = 8;
                }
            } else if normalized.y > 0. {
                indices.first = 4;
            } else {
                indices.first = 0;
            }
            indices.last = indices.first + 3;
            timer.unpause();
        } else {
            *velocity = LinearVelocity(Vec2::ZERO);
            timer.pause();
            if let Some(atlas) = &mut sprite.texture_atlas {
                atlas.index = indices.first;
            }
        }
    }
}

fn camera_zoom_handle(
    keyboard: Res<ButtonInput<KeyCode>>,
    mut camera_transform: Single<&mut Transform, With<Camera2d>>,
) {
    for pressed in keyboard.get_pressed() {
        match *pressed {
            KeyCode::Equal => {
                let new_scale_x = camera_transform.scale.x * CAMERA_SCALE_STEP;
                let new_scale_y = camera_transform.scale.y * CAMERA_SCALE_STEP;

                camera_transform.scale.x = new_scale_x.clamp(CAMERA_SCALE_MIN, CAMERA_SCALE_MAX);
                camera_transform.scale.y = new_scale_y.clamp(CAMERA_SCALE_MIN, CAMERA_SCALE_MAX);
            }
            KeyCode::Minus => {
                let new_scale_x = camera_transform.scale.x / CAMERA_SCALE_STEP;
                let new_scale_y = camera_transform.scale.y / CAMERA_SCALE_STEP;

                camera_transform.scale.x = new_scale_x.clamp(CAMERA_SCALE_MIN, CAMERA_SCALE_MAX);
                camera_transform.scale.y = new_scale_y.clamp(CAMERA_SCALE_MIN, CAMERA_SCALE_MAX);
            }
            _ => {}
        }
    }
}

fn camera_follow(
    mut camera_transform: Single<&mut Transform, (With<Camera>, Without<Player>)>,
    player_transform: Single<&Transform, With<Player>>,
    level_bounds: Res<LevelBounds>,
) {
    camera_transform.translation.x = player_transform
        .translation
        .x
        .clamp(level_bounds.left, level_bounds.right);
    camera_transform.translation.y = player_transform
        .translation
        .y
        .clamp(level_bounds.bottom, level_bounds.top);
}

fn chicken_spawner(
    mut commands: Commands,
    time: Res<Time>,
    mut spawner_timer: Single<&mut SpawnTimer, With<Spawner>>,
    player_transform: Single<&Transform, With<Player>>,
    asset_server: Res<AssetServer>,
    mut texture_atlas_layouts: ResMut<Assets<TextureAtlasLayout>>,
) {
    spawner_timer.tick(time.delta());

    if spawner_timer.just_finished() {
        let chicken_texture = asset_server
            .load("Sprout Lands - Sprites - Basic pack/Characters/Free Chicken Sprites.png");
        let chicken_layout = TextureAtlasLayout::from_grid(UVec2::splat(16), 4, 2, None, None);
        let chicken_atlas_layout = texture_atlas_layouts.add(chicken_layout);

        let animation_indices = AnimationIndices::default();
        let mut rng = rand::rng();

        for _ in 0..ENEMY_PER_WAVE {
            let angle = rng.random_range(0.0..std::f32::consts::TAU);
            let offset = Vec2::new(SPAWN_RADIUS_LR * angle.cos(), SPAWN_RADIUS_TB * angle.sin());

            let spwn_pos = player_transform.translation + offset.extend(1.);

            commands.spawn((
                Chicken,
                Damage { damage: 1. },
                Health {
                    max: 10.0,
                    current: 10.0,
                },
                Sprite::from_atlas_image(
                    chicken_texture.clone(),
                    TextureAtlas {
                        layout: chicken_atlas_layout.clone(),
                        index: 0,
                    },
                ),
                Transform {
                    translation: spwn_pos,
                    scale: Vec3::splat(PLAYER_SPRITE_SCALE),
                    ..default()
                },
                animation_indices.clone(),
                AnimationTimer(Timer::from_seconds(0.15, TimerMode::Repeating)),
                RigidBody::Dynamic,
                Collider::circle(CHICKEN_COLLIDER_RADIUS),
                CollisionLayers::new(
                    LayerMask(1 << CHICKEN_COLLISION_LAYER),
                    LayerMask(
                        (1 << PLAYER_COLLISION_LAYER)
                            | (1 << CHICKEN_COLLISION_LAYER)
                            | (1 << BULLET_COLLISION_LAYER),
                    ),
                ),
                LockedAxes::ROTATION_LOCKED,
                CollisionEventsEnabled,
            ));
        }
    }
}

fn chicken_movement(
    mut chicken_query: Query<
        (
            &Transform,
            &mut Sprite,
            &mut AnimationIndices,
            &mut AnimationTimer,
            &mut LinearVelocity,
        ),
        (With<Chicken>, Without<Player>),
    >,
    player_transform: Single<&Transform, (With<Player>, Without<Chicken>)>,
) {
    for (transform, mut sprite, mut indices, mut timer, mut velocity) in &mut chicken_query {
        let direction = player_transform.translation.truncate() - transform.translation.truncate();

        if direction.length() > 0.0 {
            let direction_n = direction.normalize();
            *velocity = LinearVelocity(direction_n * CHICKEN_SPEED);

            indices.first = 4;
            indices.last = indices.first + 3;

            sprite.flip_x = direction_n.x <= 0.;

            timer.unpause();
        } else {
            *velocity = LinearVelocity(Vec2::ZERO);
            timer.pause();
            if let Some(atlas) = &mut sprite.texture_atlas {
                atlas.index = indices.first;
            }
        }
    }
}

fn shooting_system(
    mut commands: Commands,
    time: Res<Time>,
    player: Single<(Entity, &GlobalTransform), (With<Player>, Without<Chicken>)>,
    chicken_query: Query<(Entity, &GlobalTransform), (With<Chicken>, Without<Player>)>,
    mut weapon_query: Query<(&mut RangeWeapon, &ChildOf), With<RangeWeapon>>,
    asset_server: Res<AssetServer>,
) {
    let player_pos = player.1.translation().truncate();

    for (mut weapon, parent) in &mut weapon_query {
        if parent.0 != player.0 {
            continue;
        }
        weapon.fire_timer.tick(time.delta());
        if !weapon.fire_timer.just_finished() {
            continue;
        }

        let mut nearest: Option<(Entity, f32)> = None;
        for (entity, gt) in &chicken_query {
            let dist = player_pos.distance(gt.translation().truncate());
            if dist <= weapon.range && (nearest.is_none() || dist < nearest.unwrap().1) {
                nearest = Some((entity, dist));
            }
        }

        let Some((target_entity, _)) = nearest else {
            continue;
        };

        let target_pos = chicken_query
            .get(target_entity)
            .unwrap()
            .1
            .translation()
            .truncate();
        let direction = (target_pos - player_pos).normalize();

        let projectile_pos = player_pos + direction * 5.;

        let bullet_image = asset_server.load("weapons/bullet-4x4.png");
        commands.spawn((
            Sprite::from_image(bullet_image),
            Transform::from_translation(projectile_pos.extend(1.)).with_scale(Vec3::splat(3.)),
            RigidBody::Dynamic,
            Collider::circle(BULLET_COLLIDER_RADIUS),
            LinearVelocity(direction * weapon.projectile_speed),
            CollisionLayers::new(
                LayerMask(1 << BULLET_COLLISION_LAYER),
                LayerMask(1 << CHICKEN_COLLISION_LAYER),
            ),
            Projectile {
                onwer: player.0,
                damage: weapon.damage,
            },
            ProjectileLifetime(Timer::from_seconds(3., TimerMode::Once)),
            LockedAxes::ROTATION_LOCKED,
            CollisionEventsEnabled,
        ));
    }
}

fn check_projectile_lifetime(
    mut commands: Commands,
    mut projectile_query: Query<(Entity, &mut ProjectileLifetime), With<Projectile>>,
    time: Res<Time>,
) {
    for (e, mut lt) in &mut projectile_query {
        lt.tick(time.delta());
        if lt.just_finished() {
            commands.entity(e).despawn();
        }
    }
}

fn shooting_damage_system(
    mut commands: Commands,
    asset_server: Res<AssetServer>,
    mut collision_events: MessageReader<CollisionStart>,
    projectile_query: Query<(Entity, &Projectile)>,
    mut chicken_query: Query<(&mut Health, &GlobalTransform), With<Chicken>>,
) {
    for CollisionStart {
        collider1,
        collider2,
        ..
    } in collision_events.read()
    {
        let (pe, che) = if projectile_query.get(*collider1).is_ok() {
            (*collider1, *collider2)
        } else if projectile_query.get(*collider2).is_ok() {
            (*collider2, *collider1)
        } else {
            continue;
        };

        if let Ok((mut health, gt)) = chicken_query.get_mut(che)
            && let Ok((_, proj)) = projectile_query.get(pe)
        {
            health.current -= proj.damage;
            if health.current <= 0. {
                commands.entity(che).despawn();
                let exp_image = asset_server.load("weapons/bullet-4x4.png");
                commands.spawn((
                    Experience(1),
                    Sprite::from_image(exp_image),
                    Transform::from_translation(gt.translation()).with_scale(Vec3::splat(4.)),
                    RigidBody::Dynamic,
                    Collider::circle(3.),
                    CollisionLayers::new(
                        LayerMask(1 << EXP_COLLISION_LAYER),
                        LayerMask(
                            (1 << PLAYER_PICKUP_COLLISION_LAYER) | (1 << PLAYER_COLLISION_LAYER),
                        ),
                    ),
                    CollisionEventsEnabled,
                    GravityScale(0.),
                    LinearVelocity::ZERO,
                ));
            }
        }
        commands.entity(pe).despawn();
    }
}

fn check_pickup_collisions(
    mut commands: Commands,
    mut collision_evnts: MessageReader<CollisionStart>,
    pickup_sensor: Single<Entity, With<ExpSensor>>,
    exp_query: Query<&Experience>,
) {
    for ev in collision_evnts.read() {
        let CollisionStart {
            collider1,
            collider2,
            ..
        } = *ev;
        let expe = if *pickup_sensor == collider1 && exp_query.get(collider2).is_ok() {
            collider2
        } else if *pickup_sensor == collider2 && exp_query.get(collider1).is_ok() {
            collider1
        } else {
            continue;
        };
        commands.entity(expe).insert(MagnetPull);
    }
}

fn pickup_gain_system(
    mut commands: Commands,
    mut collision_events: MessageReader<CollisionStart>,
    mut player_exp: Single<&mut PlayerLevel, With<Player>>,
    player_collider: Single<Entity, With<EnemySensor>>,
    exp_query: Query<&Experience>,
) {
    for ev in collision_events.read() {
        let CollisionStart {
            collider1,
            collider2,
            ..
        } = *ev;
        let expe = if *player_collider == collider1 && exp_query.get(collider2).is_ok() {
            collider2
        } else if *player_collider == collider2 && exp_query.get(collider1).is_ok() {
            collider1
        } else {
            continue;
        };

        player_exp.add(exp_query.get(expe).unwrap().0 as u64, None, None);
        commands.entity(expe).despawn();
    }
}

// fn pickup_stay_system(
//     mut exp_query: Query<&mut LinearVelocity, (With<Experience>, Without<MagnetPull>)>,
// ) {
//     for mut velocity in &mut exp_query {
//         *velocity = LinearVelocity(Vec2::ZERO)
//     }
// }

fn pickup_magnet_system(
    player_collision: Single<&GlobalTransform, With<EnemySensor>>,
    mut exp_query: Query<(&GlobalTransform, &mut LinearVelocity), With<MagnetPull>>,
) {
    let player_pos = player_collision.translation().truncate();
    for (exp_gt, mut velocity) in &mut exp_query {
        let exp_pos = exp_gt.translation().truncate();
        let direction = (player_pos - exp_pos).normalize();
        let distance = player_pos.distance(exp_pos);

        *velocity =
            LinearVelocity(direction * (EXP_MAGNET_SPEED / distance.powi(2)).clamp(300., 1500.));
    }
}

fn player_damage_system(
    mut collision_events: MessageReader<CollisionStart>,
    player_collider: Single<Entity, (With<EnemySensor>, With<Collider>)>,
    mut player_hp: Single<&mut Health, With<Player>>,
    enemy_collider_query: Query<(Entity, &Damage), (With<Chicken>, With<Collider>)>,
    mut game_state: ResMut<NextState<GameState>>,
) {
    for ev in collision_events.read() {
        let CollisionStart {
            collider1,
            collider2,
            ..
        } = *ev;
        let enemye = if *player_collider == collider1 && enemy_collider_query.get(collider2).is_ok()
        {
            collider2
        } else if *player_collider == collider2 && enemy_collider_query.get(collider1).is_ok() {
            collider1
        } else {
            continue;
        };

        player_hp.current -= enemy_collider_query.get(enemye).unwrap().1.damage;
        if player_hp.current <= 0. {
            game_state.set(GameState::Menu);
        }
    }
}

fn player_health_bar_system(
    player_hp: Single<(&Health, Entity), With<Player>>,
    mut player_hp_bar: Single<(&mut Text, &ChildOf)>,
) {
    log::info!(
        "player {} - player as parent {}",
        player_hp.1,
        player_hp_bar.1.parent()
    );
    if player_hp_bar.1.parent() == player_hp.1 {
        log::info!("update hp");
        player_hp_bar.0.0 = format!("HP: [{:.2}]", player_hp.0.current)
    }
}
