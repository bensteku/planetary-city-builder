use super::BlackHoleLensingSettings;
use bevy::{
    core_pipeline::{
        Core3dSystems, FullscreenShader, prepass::ViewPrepassTextures, schedule::Core3d,
        tonemapping::tonemapping,
    },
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
            binding_types::{sampler, texture_2d, texture_depth_2d_multisampled, uniform_buffer},
        },
        renderer::{RenderContext, RenderDevice, ViewQuery},
        view::ViewTarget,
    },
};

const LENSING_SHADER_PATH: &str = "shaders/black_hole_lensing.wesl";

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
            apply_lensing
                .before(tonemapping)
                .in_set(Core3dSystems::PostProcess),
        );
}

#[derive(Resource)]
struct LensingPipeline {
    layout: BindGroupLayoutDescriptor,
    sampler: Sampler,
    pipeline_id: CachedRenderPipelineId,
}

#[derive(Component)]
struct LensingBindGroups {
    main: (TextureViewId, BindGroup),
    other: (TextureViewId, BindGroup),
    depth: TextureViewId,
}

fn initialize_pipeline(
    mut commands: Commands,
    render_device: Res<RenderDevice>,
    asset_server: Res<AssetServer>,
    fullscreen_shader: Res<FullscreenShader>,
    pipeline_cache: Res<PipelineCache>,
) {
    let layout = BindGroupLayoutDescriptor::new(
        "black_hole_lensing_bind_group_layout",
        &BindGroupLayoutEntries::sequential(
            ShaderStages::FRAGMENT,
            (
                texture_2d(TextureSampleType::Float { filterable: true }),
                sampler(SamplerBindingType::Filtering),
                texture_depth_2d_multisampled(),
                uniform_buffer::<BlackHoleLensingSettings>(true),
            ),
        ),
    );
    let sampler = render_device.create_sampler(&SamplerDescriptor::default());
    let pipeline_id = pipeline_cache.queue_render_pipeline(RenderPipelineDescriptor {
        label: Some("black_hole_lensing_pipeline".into()),
        layout: vec![layout.clone()],
        vertex: fullscreen_shader.to_vertex_state(),
        fragment: Some(FragmentState {
            shader: asset_server.load(LENSING_SHADER_PATH),
            targets: vec![Some(ColorTargetState {
                format: TextureFormat::Rgba16Float,
                blend: None,
                write_mask: ColorWrites::ALL,
            })],
            ..default()
        }),
        ..default()
    });
    commands.insert_resource(LensingPipeline {
        layout,
        sampler,
        pipeline_id,
    });
}

fn prepare_bind_groups(
    mut commands: Commands,
    mut views: Query<(
        Entity,
        &ViewTarget,
        &ViewPrepassTextures,
        Option<&mut LensingBindGroups>,
    )>,
    lensing_pipeline: Option<Res<LensingPipeline>>,
    pipeline_cache: Res<PipelineCache>,
    settings_uniforms: Res<ComponentUniforms<BlackHoleLensingSettings>>,
    render_device: Res<RenderDevice>,
) {
    let Some(lensing_pipeline) = lensing_pipeline else {
        return;
    };
    let Some(settings_binding) = settings_uniforms.uniforms().binding() else {
        return;
    };

    let create_bind_group = |color: &TextureView, depth: &TextureView| {
        (
            color.id(),
            render_device.create_bind_group(
                "black_hole_lensing_bind_group",
                &pipeline_cache.get_bind_group_layout(&lensing_pipeline.layout),
                &BindGroupEntries::sequential((
                    color,
                    &lensing_pipeline.sampler,
                    depth,
                    settings_binding.clone(),
                )),
            ),
        )
    };

    for (entity, view_target, prepass_textures, maybe_bind_groups) in &mut views {
        let Some(depth_view) = prepass_textures.depth_only_view() else {
            continue;
        };
        let main_texture = view_target.main_texture_view();
        let other_texture = view_target.main_texture_other_view();
        let depth_id = depth_view.id();
        let is_current = maybe_bind_groups.as_ref().is_some_and(|bind_groups| {
            bind_groups.main.0 == main_texture.id()
                && bind_groups.other.0 == other_texture.id()
                && bind_groups.depth == depth_id
        });
        if is_current {
            continue;
        }

        let bind_groups = LensingBindGroups {
            main: create_bind_group(main_texture, depth_view),
            other: create_bind_group(other_texture, depth_view),
            depth: depth_id,
        };
        commands.entity(entity).insert(bind_groups);
    }
}

#[allow(clippy::too_many_arguments)]
fn apply_lensing(
    view: ViewQuery<(
        &ViewTarget,
        &BlackHoleLensingSettings,
        &DynamicUniformIndex<BlackHoleLensingSettings>,
        &LensingBindGroups,
    )>,
    lensing_pipeline: Option<Res<LensingPipeline>>,
    pipeline_cache: Res<PipelineCache>,
    mut render_context: RenderContext,
) {
    let Some(lensing_pipeline) = lensing_pipeline else {
        return;
    };
    let (view_target, settings, settings_index, bind_groups) = view.into_inner();
    if settings.lens.w <= 0.0 {
        return;
    }
    let Some(pipeline) = pipeline_cache.get_render_pipeline(lensing_pipeline.pipeline_id) else {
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
                label: Some("black_hole_lensing_pass"),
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
