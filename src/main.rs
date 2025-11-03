use rand::Rng;
use std::hint::unreachable_unchecked;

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
const PLAYER_SPEED: f32 = 200.;

const CHICKEN_SPEED: f32 = 100.;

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

fn main() {
    App::new()
        .add_plugins(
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
        )
        .insert_resource(ClearColor(BACKGROUND_COLOR))
        .init_state::<GameState>()
        .add_systems(Startup, setup_menu)
        .add_systems(Update, button_menu_system.run_if(in_state(GameState::Menu)))
        .add_systems(
            OnEnter(GameState::Game),
            (clean_menu, setup_game.after(clean_menu)),
        )
        .add_systems(
            Update,
            (
                animate_sprite,
                player_movement,
                chicken_movement,
                chicken_spawner,
                camera_follow,
                camera_zoom_handle,
                update_top_ui
                    .after(player_movement)
                    .after(camera_zoom_handle),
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

fn clean_menu(mut commands: Commands, main_menu: Query<Entity, With<Name>>) {
    for e in &main_menu {
        commands.entity(e).despawn();
    }
}

fn setup_game(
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

    commands.spawn((Camera2d, Transform::from_xyz(0., 0., 999.)));

    commands.spawn((
        Name::new("top_ui"),
        Node {
            top: px(20),
            left: px(20),
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Start,
            flex_direction: FlexDirection::Column,
            ..default()
        },
        children![
            (
                Text::new("position:"),
                Name::new("pos_ui"),
                TextFont {
                    font_size: 15.,
                    ..default()
                },
            ),
            (
                Text::new("zoom:"),
                Name::new("zoom_ui"),
                TextFont {
                    font_size: 13.,
                    ..default()
                },
            )
        ],
    ));

    commands.spawn((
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
            scale: Vec3::splat(4.),
            ..default()
        },
        animation_indices,
        Player,
        AnimationTimer(Timer::from_seconds(0.15, TimerMode::Repeating)),
    ));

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
    for (sprite, transform) in tilemap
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
    ));
}

fn update_top_ui(
    top_ui_query: Query<(&Name, &Children), (Without<Button>, With<Node>)>,
    player_position: Single<&Transform, With<Player>>,
    camera_transform: Single<&Transform, With<Camera2d>>,
    mut text_query: Query<(&mut Text, &Name)>,
) {
    for (name, children) in top_ui_query {
        if name.as_str() != "top_ui" {
            return;
        }

        for child in children {
            let (mut text, child_name) = text_query.get_mut(*child).unwrap();
            match child_name.as_str() {
                "pos_ui" => {
                    text.0 = format!(
                        "position: x[{:.2}] y[{:.2}]",
                        player_position.translation.x, player_position.translation.y
                    )
                }
                "zoom_ui" => text.0 = format!("zoom: [{:.2}]", camera_transform.scale.x),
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
    time: Res<Time>,
    keyboard: Res<ButtonInput<KeyCode>>,
    mut query: Query<
        (
            &mut Transform,
            &mut AnimationIndices,
            &mut AnimationTimer,
            &mut Sprite,
        ),
        With<Player>,
    >,
) {
    for (mut transform, mut indices, mut timer, mut sprite) in &mut query {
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
            if direction.x > 0. {
                indices.first = 12;
            } else if direction.x < 0. {
                indices.first = 8;
            } else if direction.y > 0. {
                indices.first = 4;
            } else if direction.y < 0. {
                indices.first = 0;
            }
            transform.translation +=
                (direction.normalize() * PLAYER_SPEED * time.delta_secs()).extend(0.0);
            indices.last = indices.first + 3;
            timer.unpause();
        } else {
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
                Sprite::from_atlas_image(
                    chicken_texture.clone(),
                    TextureAtlas {
                        layout: chicken_atlas_layout.clone(),
                        index: 0,
                    },
                ),
                Transform {
                    translation: spwn_pos,
                    scale: Vec3::splat(4.),
                    ..default()
                },
                animation_indices.clone(),
                AnimationTimer(Timer::from_seconds(0.15, TimerMode::Repeating)),
            ));
        }
    }
}

fn chicken_movement(
    time: Res<Time>,
    mut chicken_query: Query<
        (
            &mut Transform,
            &mut Sprite,
            &mut AnimationIndices,
            &mut AnimationTimer,
        ),
        (With<Chicken>, Without<Player>),
    >,
    player_transform: Single<&Transform, (With<Player>, Without<Chicken>)>,
) {
    for (mut transform, mut sprite, mut indices, mut timer) in &mut chicken_query {
        let direction = Vec2::new(
            player_transform.translation.x - transform.translation.x,
            player_transform.translation.y - transform.translation.y,
        );

        if direction.length() > 0.0 {
            indices.first = 4;
            indices.last = indices.first + 3;
            if direction.x > 0. {
                sprite.flip_x = false;
            } else if direction.x < 0. {
                sprite.flip_x = true;
            }
            transform.translation +=
                (direction.normalize() * CHICKEN_SPEED * time.delta_secs()).extend(0.0);
            timer.unpause();
        } else {
            timer.pause();
            if let Some(atlas) = &mut sprite.texture_atlas {
                atlas.index = indices.first;
            }
        }
    }
}
