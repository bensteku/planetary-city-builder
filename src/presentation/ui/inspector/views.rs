use bevy::prelude::*;

use crate::presentation::{
    actions::PresentationViewMode,
    navigation::NavigationMode,
    ui::{
        formatting::{
            estimate_orbit_period_s, format_body_classification, format_density_g_cm3,
            format_distance_m, format_effective_temperature, format_interstellar_distance_m,
            format_luminosity, format_mass, format_period_s, format_radius, format_spin_period,
            format_surface_gravity,
        },
        interactions::{UiButtonAction, UiButtonTone, interactive_bundle},
        theme::{UiPalette, body_kind_color},
    },
};
use crate::starfield::StarfieldPositionM;
use crate::universe::{
    BodyId, BodyKind, BodyRecord, ColonyRecord, GlobalSystemRecord, PlanetHabitabilityAssessment,
    RingGenerationOutcome, RingMaterial,
};

pub(super) fn build_system_inspector(
    commands: &mut Commands,
    container: Entity,
    record: &GlobalSystemRecord,
    active_position: Option<StarfieldPositionM>,
    palette: &UiPalette,
) {
    let system = record.system();
    let centers: Vec<_> = system
        .bodies
        .iter()
        .filter(|b| b.kind.is_system_center())
        .collect();
    let primary_kind = centers.first().map_or(BodyKind::Star, |b| b.kind);
    let primary_label = centers
        .first()
        .map(|b| format_body_classification(b))
        .unwrap_or_else(|| "STELLAR SYSTEM".to_owned());
    let planets = system
        .bodies
        .iter()
        .filter(|b| matches!(b.kind, BodyKind::RockyPlanet | BodyKind::GasGiant))
        .count();
    let major_moons = system
        .bodies
        .iter()
        .filter(|b| matches!(b.kind, BodyKind::RockyMoon | BodyKind::IcyMoon))
        .count();
    let minor_moons = system
        .bodies
        .iter()
        .filter(|b| b.kind == BodyKind::MinorMoon)
        .count();
    let habitable_candidates = system
        .habitability_screen
        .planet_assessments
        .iter()
        .filter(|a| a.stable_family_orbit && a.orbit_flux_coverage.unwrap_or(0.0) >= 0.5)
        .count();
    let distance_label = active_position
        .and_then(|origin| {
            record
                .localization()
                .position_m()
                .offset_from(origin)
                .length_m()
        })
        .map_or_else(|| "--".to_owned(), format_interstellar_distance_m);

    let metrics = vec![
        ("PRIMARY", primary_label),
        ("STARS / CENTERS", centers.len().to_string()),
        ("PLANETS", planets.to_string()),
        ("MAJOR MOONS", major_moons.to_string()),
        ("MINOR MOONS", minor_moons.to_string()),
        ("DISTANCE", distance_label),
        ("HAB. CANDIDATES", habitable_candidates.to_string()),
        ("SYSTEM SEED", system.seed.to_string()),
    ];

    commands.entity(container).with_children(|col| {
        spawn_inspector_header(
            col,
            &system.name.to_uppercase(),
            "CATALOGED STAR SYSTEM",
            body_kind_color(primary_kind),
            UiButtonAction::ClearSystemSelection,
            palette,
        );
        spawn_metric_grid(col, &metrics, palette);

        col.spawn(Node {
            flex_direction: FlexDirection::Row,
            column_gap: px(8.0),
            margin: UiRect::top(px(4.0)),
            ..default()
        })
        .with_children(|actions| {
            spawn_action_button(
                actions,
                "ENTER SYSTEM",
                UiButtonAction::SetViewMode(PresentationViewMode::System),
                UiButtonTone::PrimaryAccent,
                palette,
            );
        });
    });
}

#[allow(clippy::too_many_arguments)]
pub(super) fn build_body_inspector(
    commands: &mut Commands,
    container: Entity,
    record: &BodyRecord,
    host_mass_kg: Option<f64>,
    (major_moons, minor_moons): (usize, usize),
    hab_assessment: Option<PlanetHabitabilityAssessment>,
    colony: Option<&ColonyRecord>,
    rocket_target: Option<BodyId>,
    nav_mode: NavigationMode,
    palette: &UiPalette,
) {
    let classification = format_body_classification(record);
    let mut metrics = vec![
        ("MASS", format_mass(record.mass_kg, record.kind)),
        ("RADIUS", format_radius(record.radius_m, record.kind)),
        (
            "GRAVITY",
            format_surface_gravity(record.surface_gravity_m_s2()),
        ),
        (
            "DENSITY",
            format_density_g_cm3(record.mass_kg, record.radius_m),
        ),
    ];

    if let Some(temp) = format_effective_temperature(record) {
        metrics.push(("EFF. TEMP", temp));
    }
    if let Some(luminosity_w) = record.emitted_luminosity_w() {
        metrics.push(("LUMINOSITY", format_luminosity(luminosity_w)));
    }
    if let Some(orbit) = record.orbit {
        metrics.push((
            "SEMI-MAJOR AXIS",
            format_distance_m(orbit.semi_major_axis_m),
        ));
        metrics.push(("ECCENTRICITY", format!("{:.3}", orbit.eccentricity)));
        if let Some(period_s) = host_mass_kg
            .and_then(|host| estimate_orbit_period_s(orbit.semi_major_axis_m, host, record.mass_kg))
        {
            metrics.push(("ORBIT PERIOD", format_period_s(period_s)));
        }
    }
    metrics.push((
        "ROTATION",
        format_spin_period(record.spin.angular_speed_rad_s),
    ));

    if matches!(record.kind, BodyKind::RockyPlanet | BodyKind::GasGiant) {
        let rings = match record.ring_generation.as_ref() {
            Some(RingGenerationOutcome::Generated { profile, .. }) => match profile.material {
                RingMaterial::WaterIce => "Water Ice",
                RingMaterial::SilicateRock => "Silicate Rock",
                RingMaterial::DustyMix => "Dusty Mix",
            },
            _ => "None",
        };
        metrics.push(("RING SYSTEM", rings.to_owned()));
        metrics.push(("MOONS", format!("{major_moons} maj / {minor_moons} min")));
    }

    if let Some(disk) = record.accretion_disk {
        metrics.push(("DISK OUTER", format_distance_m(disk.outer_radius_m)));
    }

    commands.entity(container).with_children(|col| {
        spawn_inspector_header(
            col,
            &record.name.to_uppercase(),
            &classification,
            body_kind_color(record.kind),
            UiButtonAction::ClearSelection,
            palette,
        );

        if let Some(colony) = colony {
            spawn_colony_badge(col, colony, palette);
        }

        if let Some(assessment) = hab_assessment {
            spawn_habitability_badge(col, assessment, palette);
        }

        spawn_metric_grid(col, &metrics, palette);

        col.spawn(Node {
            flex_direction: FlexDirection::Row,
            flex_wrap: FlexWrap::Wrap,
            column_gap: px(6.0),
            row_gap: px(6.0),
            margin: UiRect::top(px(4.0)),
            ..default()
        })
        .with_children(|actions| {
            if nav_mode != NavigationMode::Focused {
                spawn_action_button(
                    actions,
                    "FOCUS",
                    UiButtonAction::FocusBody(record.id),
                    UiButtonTone::PrimaryAccent,
                    palette,
                );
            } else {
                spawn_action_button(
                    actions,
                    "OVERVIEW",
                    UiButtonAction::ReturnToOverview,
                    UiButtonTone::Standard,
                    palette,
                );
            }

            if record.kind == BodyKind::MinorMoon && nav_mode == NavigationMode::Focused {
                spawn_action_button(
                    actions,
                    "REROLL SHAPE",
                    UiButtonAction::RegenerateMinorBodyAppearance(record.id),
                    UiButtonTone::PrimaryAccent,
                    palette,
                );
            }

            if !record.kind.is_system_center() {
                if colony.is_none() {
                    spawn_action_button(
                        actions,
                        "ESTABLISH COLONY",
                        UiButtonAction::EstablishColony(record.id),
                        UiButtonTone::PrimaryAccent,
                        palette,
                    );
                } else if let Some(destination) = rocket_target {
                    spawn_action_button(
                        actions,
                        "LAUNCH ROCKET",
                        UiButtonAction::LaunchRocket {
                            origin: record.id,
                            destination,
                        },
                        UiButtonTone::PrimaryAccent,
                        palette,
                    );
                }
            }
        });
    });
}

fn spawn_colony_badge(
    parent: &mut ChildSpawnerCommands,
    colony: &ColonyRecord,
    palette: &UiPalette,
) {
    let label = format!(
        "{}  |  {}  |  POP {}",
        colony.name.to_uppercase(),
        colony.tier_label(),
        colony.population
    );
    parent
        .spawn((
            Node {
                width: percent(100.0),
                padding: UiRect::axes(px(8.0), px(5.0)),
                border: UiRect::all(px(1.0)),
                ..default()
            },
            BackgroundColor(palette.active_green_surface),
            BorderColor::all(palette.active_green_border),
        ))
        .with_children(|badge| {
            badge.spawn((
                Text::new(label),
                TextFont::from_font_size(9.5),
                TextColor(palette.active_green),
            ));
        });
}

fn spawn_inspector_header(
    parent: &mut ChildSpawnerCommands,
    title: &str,
    subtitle: &str,
    accent_dot: Color,
    close_action: UiButtonAction,
    palette: &UiPalette,
) {
    parent
        .spawn(Node {
            flex_direction: FlexDirection::Row,
            justify_content: JustifyContent::SpaceBetween,
            align_items: AlignItems::FlexStart,
            column_gap: px(8.0),
            ..default()
        })
        .with_children(|header| {
            header
                .spawn(Node {
                    flex_direction: FlexDirection::Column,
                    row_gap: px(3.0),
                    ..default()
                })
                .with_children(|titles| {
                    titles
                        .spawn(Node {
                            flex_direction: FlexDirection::Row,
                            align_items: AlignItems::Center,
                            column_gap: px(7.0),
                            ..default()
                        })
                        .with_children(|row| {
                            row.spawn((
                                Node {
                                    width: px(8.0),
                                    height: px(8.0),
                                    border_radius: BorderRadius::all(px(4.0)),
                                    ..default()
                                },
                                BackgroundColor(accent_dot),
                            ));
                            row.spawn((
                                Text::new(title),
                                TextFont::from_font_size(14.0),
                                TextColor(palette.text_primary),
                            ));
                        });
                    titles.spawn((
                        Text::new(subtitle),
                        TextFont::from_font_size(10.0),
                        TextColor(palette.accent_orange),
                    ));
                });

            header
                .spawn((
                    interactive_bundle(close_action, UiButtonTone::Subtle),
                    Node {
                        padding: UiRect::axes(px(7.0), px(2.0)),
                        border: UiRect::all(px(1.0)),
                        ..default()
                    },
                    BackgroundColor(Color::NONE),
                    BorderColor::all(Color::NONE),
                ))
                .with_children(|close| {
                    close.spawn((
                        Text::new("X"),
                        TextFont::from_font_size(11.0),
                        TextColor(palette.text_secondary),
                    ));
                });
        });
}

fn spawn_habitability_badge(
    parent: &mut ChildSpawnerCommands,
    assessment: PlanetHabitabilityAssessment,
    palette: &UiPalette,
) {
    let coverage = assessment.orbit_flux_coverage.unwrap_or(0.0);
    let (label, fg, bg, border) = if assessment.stable_family_orbit && coverage >= 0.5 {
        (
            format!("HABITABLE ZONE  {:.0}% ORBIT FLUX", coverage * 100.0),
            palette.active_green,
            palette.active_green_surface,
            palette.active_green_border,
        )
    } else if assessment.stable_family_orbit && coverage > 0.0 {
        (
            format!("MARGINAL FLUX  {:.0}% COVERAGE", coverage * 100.0),
            palette.warning_amber,
            palette.accent_orange_surface,
            palette.border_accent,
        )
    } else if assessment.stable_family_orbit {
        (
            "OUTSIDE HABITABLE FLUX".to_owned(),
            palette.text_secondary,
            palette.surface_recessed,
            palette.border_subtle,
        )
    } else {
        (
            "UNSTABLE ORBITAL FAMILY".to_owned(),
            palette.warning_amber,
            palette.surface_recessed,
            palette.border_subtle,
        )
    };

    parent
        .spawn((
            Node {
                width: percent(100.0),
                padding: UiRect::axes(px(8.0), px(5.0)),
                border: UiRect::all(px(1.0)),
                ..default()
            },
            BackgroundColor(bg),
            BorderColor::all(border),
        ))
        .with_children(|badge| {
            badge.spawn((
                Text::new(label),
                TextFont::from_font_size(9.5),
                TextColor(fg),
            ));
        });
}

fn spawn_metric_grid(
    parent: &mut ChildSpawnerCommands,
    metrics: &[(&str, String)],
    palette: &UiPalette,
) {
    parent
        .spawn(Node {
            width: percent(100.0),
            display: Display::Grid,
            grid_template_columns: vec![GridTrack::flex(1.0), GridTrack::flex(1.0)],
            column_gap: px(6.0),
            row_gap: px(6.0),
            ..default()
        })
        .with_children(|grid| {
            for (label, value) in metrics {
                grid.spawn((
                    Node {
                        flex_direction: FlexDirection::Column,
                        row_gap: px(2.0),
                        padding: UiRect::axes(px(8.0), px(5.0)),
                        border: UiRect::all(px(1.0)),
                        ..default()
                    },
                    BackgroundColor(palette.surface_recessed),
                    BorderColor::all(Color::srgba(0.88, 0.44, 0.18, 0.14)),
                ))
                .with_children(|cell| {
                    cell.spawn((
                        Text::new(*label),
                        TextFont::from_font_size(8.5),
                        TextColor(palette.text_muted),
                    ));
                    cell.spawn((
                        Text::new(value.clone()),
                        TextFont::from_font_size(11.0),
                        TextColor(palette.text_primary),
                    ));
                });
            }
        });
}

fn spawn_action_button(
    parent: &mut ChildSpawnerCommands,
    label: &str,
    action: UiButtonAction,
    tone: UiButtonTone,
    palette: &UiPalette,
) {
    parent
        .spawn((
            interactive_bundle(action, tone),
            Node {
                flex_grow: 1.0,
                padding: UiRect::axes(px(12.0), px(7.0)),
                border: UiRect::all(px(1.0)),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                ..default()
            },
            BackgroundColor(palette.accent_orange_surface),
            BorderColor::all(palette.border_accent),
        ))
        .with_children(|btn| {
            btn.spawn((
                Text::new(label),
                TextFont::from_font_size(10.5),
                TextColor(palette.text_primary),
            ));
        });
}
