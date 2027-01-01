use super::DopplerShiftSettings;
use bevy::{
    core_pipeline::{Core3dSystems, FullscreenShader, schedule::Core3d, tonemapping::tonemapping},
    prelude::*,
    render::{
        Render, RenderApp, RenderStartup, RenderSystems,
        extract_component::{ComponentUniforms, DynamicUniformIndex},
        render_resource::{
            BindGroup, BindGroupEntries, BindGroupLayoutDescriptor, BindGroupLayoutEntries,
            CachedRenderPipelineId, ColorTargetState, ColorWrites, FragmentState, Operations,
            PipelineCache, RenderPassColorAttachment, RenderPassDescriptor,
            RenderPipelineDescriptor, Sampler, SamplerBindingType, SamplerDescriptor, ShaderStages,
            TextureFormat, TextureSampleType, TextureView, TextureViewId,
            binding_types::{sampler, texture_2d, uniform_buffer},
        },
        renderer::{RenderContext, RenderDevice, ViewQuery},
        view::ViewTarget,
    },
};

const DOPPLER_SHADER_PATH: &str = "shaders/doppler_shift.wesl";

pub(super) fn configure(app: &mut App) {
    let Some(render_app) = app.get_sub_app_mut(RenderApp) else {
        return;
    };

    render_app
        .add_systems(RenderStartup, initialize_pipeline)
        .add_systems(
            Render,
            prepare_bind_groups.in_set(RenderSystems::PrepareBindGroups),
        )
        .add_systems(
            Core3d,
            apply_doppler_shift
                .before(tonemapping)
                .in_set(Core3dSystems::PostProcess),
        );
}

#[derive(Resource)]
struct DopplerPipeline {
    layout: BindGroupLayoutDescriptor,
    sampler: Sampler,
    pipeline_id: CachedRenderPipelineId,
}

#[derive(Component)]
struct DopplerBindGroups {
    main: (TextureViewId, BindGroup),
    other: (TextureViewId, BindGroup),
}

fn initialize_pipeline(
    mut commands: Commands,
    render_device: Res<RenderDevice>,
    asset_server: Res<AssetServer>,
    fullscreen_shader: Res<FullscreenShader>,
    pipeline_cache: Res<PipelineCache>,
) {
    let layout = BindGroupLayoutDescriptor::new(
        "doppler_shift_bind_group_layout",
        &BindGroupLayoutEntries::sequential(
            ShaderStages::FRAGMENT,
            (
                texture_2d(TextureSampleType::Float { filterable: true }),
                sampler(SamplerBindingType::Filtering),
                uniform_buffer::<DopplerShiftSettings>(true),
            ),
        ),
    );
    let sampler = render_device.create_sampler(&SamplerDescriptor {
        mag_filter: bevy::render::render_resource::FilterMode::Linear,
        min_filter: bevy::render::render_resource::FilterMode::Linear,
        ..default()
    });
    let pipeline_id = pipeline_cache.queue_render_pipeline(RenderPipelineDescriptor {
        label: Some("doppler_shift_pipeline".into()),
        layout: vec![layout.clone()],
        vertex: fullscreen_shader.to_vertex_state(),
        fragment: Some(FragmentState {
            shader: asset_server.load(DOPPLER_SHADER_PATH),
            targets: vec![Some(ColorTargetState {
                format: TextureFormat::Rgba16Float,
                blend: None,
                write_mask: ColorWrites::ALL,
            })],
            ..default()
        }),
        ..default()
    });
    commands.insert_resource(DopplerPipeline {
        layout,
        sampler,
        pipeline_id,
    });
}

fn prepare_bind_groups(
    mut commands: Commands,
    mut views: Query<
        (Entity, &ViewTarget, Option<&mut DopplerBindGroups>),
        With<DopplerShiftSettings>,
    >,
    doppler_pipeline: Option<Res<DopplerPipeline>>,
    pipeline_cache: Res<PipelineCache>,
    settings_uniforms: Res<ComponentUniforms<DopplerShiftSettings>>,
    render_device: Res<RenderDevice>,
) {
    let Some(doppler_pipeline) = doppler_pipeline else {
        return;
    };
    let Some(settings_binding) = settings_uniforms.uniforms().binding() else {
        return;
    };

    let create_bind_group = |color: &TextureView| {
        (
            color.id(),
            render_device.create_bind_group(
                "doppler_shift_bind_group",
                &pipeline_cache.get_bind_group_layout(&doppler_pipeline.layout),
                &BindGroupEntries::sequential((
                    color,
                    &doppler_pipeline.sampler,
                    settings_binding.clone(),
                )),
            ),
        )
    };

    for (entity, view_target, maybe_bind_groups) in &mut views {
        let main_texture = view_target.main_texture_view();
        let other_texture = view_target.main_texture_other_view();
        let is_current = maybe_bind_groups.as_ref().is_some_and(|bind_groups| {
            bind_groups.main.0 == main_texture.id() && bind_groups.other.0 == other_texture.id()
        });
        if is_current {
            continue;
        }

        commands.entity(entity).insert(DopplerBindGroups {
            main: create_bind_group(main_texture),
            other: create_bind_group(other_texture),
        });
    }
}

fn apply_doppler_shift(
    view: ViewQuery<(
        &ViewTarget,
        &DopplerShiftSettings,
        &DynamicUniformIndex<DopplerShiftSettings>,
        &DopplerBindGroups,
    )>,
    doppler_pipeline: Option<Res<DopplerPipeline>>,
    pipeline_cache: Res<PipelineCache>,
    mut render_context: RenderContext,
) {
    let Some(doppler_pipeline) = doppler_pipeline else {
        return;
    };
    let (view_target, settings, settings_index, bind_groups) = view.into_inner();
    if settings.params.x.abs() < 0.002 {
        return;
    }
    let Some(pipeline) = pipeline_cache.get_render_pipeline(doppler_pipeline.pipeline_id) else {
        return;
    };

    let post_process = view_target.post_process_write();
    let (_, bind_group) = if bind_groups.main.0 == post_process.source.id() {
        &bind_groups.main
    } else {
        &bind_groups.other
    };

    let mut render_pass =
        render_context
            .command_encoder()
            .begin_render_pass(&RenderPassDescriptor {
                label: Some("doppler_shift_pass"),
                color_attachments: &[Some(RenderPassColorAttachment {
                    view: post_process.destination,
                    depth_slice: None,
                    resolve_target: None,
                    ops: Operations::default(),
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
    render_pass.set_pipeline(pipeline);
    render_pass.set_bind_group(0, bind_group, &[settings_index.index()]);
    render_pass.draw(0..3, 0..1);
}
