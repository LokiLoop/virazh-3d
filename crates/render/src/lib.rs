//! wgpu (WebGL2) renderer for ВИРАЖ 3D.

pub mod mesh;
pub mod texpack;
pub use virazh_assets::vprop as props;

use virazh_assets::vcar::parse_vcar;
use glam::{Mat4, Vec3, Vec4};
use mesh::{Mesh, Vertex};
use virazh_sim::theme::{Biome, Theme};
use virazh_sim::Track;
use web_sys::HtmlCanvasElement;

const SHADER: &str = include_str!("shaders.wgsl");
const DEPTH_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct ModelUniform {
    model: [[f32; 4]; 4],
    extra: [f32; 4],
}

/// One soft camera-facing particle for the current frame.
/// `color.rgb` is linear colour; `color.a > 0` is alpha smoke, `color.a == 0` is additive glow.
#[derive(Clone, Copy, Debug)]
pub struct Sprite {
    pub pos: Vec3,
    pub size: f32,
    pub color: [f32; 4],
    pub seed: f32,
    pub wisp: f32,
}

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct SpriteVertex {
    pos: [f32; 3],
    uv: [f32; 2],
    color: [f32; 4],
    seed: [f32; 2],
}

/// One imported car instance for the current frame.
#[derive(Clone, Copy, Debug)]
pub struct CarRender {
    pub car_id: u32,
    pub model: Mat4,
    pub steer: f32,
    /// Distance rolled by the wheels (rotation = spin / wheel radius).
    pub spin: f32,
    /// Body paint override: linear rgb + strength (a = 0 keeps stock paint).
    pub paint: [f32; 4],
    /// Wheel finish override: linear rgb + negative strength (a < 0 tints rims, 0 keeps stock).
    pub rim: [f32; 4],
}

struct CarPartGpu {
    vb: wgpu::Buffer,
    ib: wgpu::Buffer,
    count: u32,
}

struct CarGpu {
    parts: Vec<CarPartGpu>,
    pivots: [Vec3; 4],
    /// Lifts the model so the lowest wheel/body vertex sits on the road surface.
    lift: f32,
    wheel_r: [f32; 4],
    bind_group: wgpu::BindGroup,
}

const XF_STRIDE: u64 = 256;
const XF_SLOTS: usize = 64;

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Globals {
    view_proj: [[f32; 4]; 4],
    cam_right: [f32; 4],
    cam_up: [f32; 4],
    cam_fwd: [f32; 4],
    cam_pos: [f32; 4],
    sun_dir: [f32; 4],
    fog_color: [f32; 4],
    params: [f32; 4],
    tint: [f32; 4],
    sky_zen: [f32; 4],  // rgb + night
    sky_hi: [f32; 4],   // rgb + clouds
    sky_lo: [f32; 4],   // rgb + synth sun
    sky_hor: [f32; 4],  // rgb + aurora
    sun_col: [f32; 4],  // rgb + wetness
    water_d: [f32; 4],  // rgb + neon band
    water_s: [f32; 4],  // rgb + coral
    road_c: [f32; 4],   // rgb + sun power
    neon_a: [f32; 4],   // rgb + lightning flash
    neon_b: [f32; 4],   // rgb
    extra_c: [f32; 4],  // x = track length
    shadow_vp: [[f32; 4]; 4],
    shadow_par: [f32; 4],
}

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct PostU {
    dir: [f32; 4],
    fx: [f32; 4],
    sun: [f32; 4],
}

const BLOOM_LEVELS: usize = 3;
const SHADOW_SIZE: u32 = 2048;
const SHADOW_RADIUS: f32 = 120.0;
const EXPOSURE: f32 = 0.94;

struct PostTargets {
    scene_view: wgpu::TextureView,
    ldr_view: wgpu::TextureView,
    comp_u: wgpu::Buffer,
    comp_dir: [f32; 4],
    bloom_views: [wgpu::TextureView; BLOOM_LEVELS],
    bright_bg: wgpu::BindGroup,
    h1_bg: wgpu::BindGroup,
    v1_bg: wgpu::BindGroup,
    h2_bg: wgpu::BindGroup,
    v2_bg: wgpu::BindGroup,
    comp_bg: wgpu::BindGroup,
    fx_bg: wgpu::BindGroup,
}

pub struct Camera {
    pub eye: Vec3,
    pub target: Vec3,
    pub fov_y: f32,
    pub aspect: f32,
    pub roll: f32,
}

impl Default for Camera {
    fn default() -> Self {
        Self {
            eye: Vec3::new(0.0, 3.0, -8.0),
            target: Vec3::new(0.0, 1.0, 10.0),
            fov_y: 1.05,
            aspect: 0.46,
            roll: 0.0,
        }
    }
}

struct Depth {
    view: wgpu::TextureView,
}

pub struct Renderer {
    surface: wgpu::Surface<'static>,
    device: wgpu::Device,
    queue: wgpu::Queue,
    config: wgpu::SurfaceConfiguration,
    depth: Depth,
    bind_group: wgpu::BindGroup,
    bind_group_full: wgpu::BindGroup,
    mat_view: wgpu::TextureView,
    shadow_bg: wgpu::BindGroup,
    globals_buf: wgpu::Buffer,
    sky_pipe: wgpu::RenderPipeline,
    world_pipe: wgpu::RenderPipeline,
    shadow_view: wgpu::TextureView,
    shadow_pipe: Option<wgpu::RenderPipeline>,
    shadow_model_pipe: Option<wgpu::RenderPipeline>,
    shadow_vp: Mat4,
    shadow_center: Vec3,
    shadow_drawn: bool,
    shadow_ok: bool,
    quality: u8,
    hd: bool,
    frame_no: u32,
    hdr: bool,
    static_vb: wgpu::Buffer,
    static_ib: wgpu::Buffer,
    static_count: u32,
    track_len: f32,
    theme: Theme,
    dyn_vb: wgpu::Buffer,
    dyn_ib: wgpu::Buffer,
    dyn_cap_v: usize,
    dyn_cap_i: usize,
    car_tex_bgl: wgpu::BindGroupLayout,
    model_pipe: wgpu::RenderPipeline,
    glass_pipe: wgpu::RenderPipeline,
    sprite_pipe: wgpu::RenderPipeline,
    sprite_vb: wgpu::Buffer,
    sprite_cap_v: usize,
    sprite_scratch: Vec<SpriteVertex>,
    post_bgl: wgpu::BindGroupLayout,
    bright_pipe: wgpu::RenderPipeline,
    blur_pipe: wgpu::RenderPipeline,
    post_pipe: wgpu::RenderPipeline,
    fx_pipe: wgpu::RenderPipeline,
    post: PostTargets,
    encode_linear: bool,
    xf_buf: wgpu::Buffer,
    xf_bg: wgpu::BindGroup,
    cars: Vec<(u32, CarGpu)>,
    pub info: String,
}

fn is_srgb_format(f: wgpu::TextureFormat) -> bool {
    matches!(f, wgpu::TextureFormat::Rgba8UnormSrgb | wgpu::TextureFormat::Bgra8UnormSrgb)
}

fn make_depth(device: &wgpu::Device, w: u32, h: u32) -> Depth {
    let tex = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("depth"),
        size: wgpu::Extent3d {
            width: w.max(1),
            height: h.max(1),
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: DEPTH_FORMAT,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
        view_formats: &[],
        texture_binding_view_dimension: None,
    });
    Depth {
        view: tex.create_view(&wgpu::TextureViewDescriptor::default()),
    }
}

fn vertex_layout() -> wgpu::VertexBufferLayout<'static> {
    const ATTRS: [wgpu::VertexAttribute; 5] = [
        wgpu::VertexAttribute {
            format: wgpu::VertexFormat::Float32x3,
            offset: 0,
            shader_location: 0,
        },
        wgpu::VertexAttribute {
            format: wgpu::VertexFormat::Float32x3,
            offset: 12,
            shader_location: 1,
        },
        wgpu::VertexAttribute {
            format: wgpu::VertexFormat::Float32x4,
            offset: 24,
            shader_location: 2,
        },
        wgpu::VertexAttribute {
            format: wgpu::VertexFormat::Float32x2,
            offset: 40,
            shader_location: 3,
        },
        wgpu::VertexAttribute {
            format: wgpu::VertexFormat::Float32,
            offset: 48,
            shader_location: 4,
        },
    ];
    wgpu::VertexBufferLayout {
        array_stride: Vertex::STRIDE,
        step_mode: wgpu::VertexStepMode::Vertex,
        attributes: &ATTRS,
    }
}

fn make_buffer(device: &wgpu::Device, size: u64, usage: wgpu::BufferUsages) -> wgpu::Buffer {
    device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("mesh"),
        size: size.max(4),
        usage: usage | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    })
}

impl Renderer {
    pub async fn new(canvas: HtmlCanvasElement) -> Result<Self, String> {
        #[cfg(not(target_arch = "wasm32"))]
        {
            let _ = canvas;
            return Err("virazh-render requires wasm32".to_string());
        }
        #[cfg(target_arch = "wasm32")]
        {
        let width = canvas.width().max(1);
        let height = canvas.height().max(1);

        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor {
            backends: wgpu::Backends::GL | wgpu::Backends::BROWSER_WEBGPU,
            ..wgpu::InstanceDescriptor::new_without_display_handle()
        });
        let surface = instance
            .create_surface(wgpu::SurfaceTarget::Canvas(canvas))
            .map_err(|e| format!("surface: {e:?}"))?;
        let adapter = instance
            .request_adapter(&wgpu::RequestAdapterOptions {
                power_preference: wgpu::PowerPreference::HighPerformance,
                force_fallback_adapter: false,
                compatible_surface: Some(&surface),
                ..Default::default()
            })
            .await
            .map_err(|e| format!("adapter: {e:?}"))?;
        let info = format!("{:?}", adapter.get_info());
        let shadow_ok = adapter
            .get_downlevel_capabilities()
            .flags
            .contains(wgpu::DownlevelFlags::COMPARISON_SAMPLERS);
        let hf = adapter.get_texture_format_features(wgpu::TextureFormat::Rgba16Float);
        let hdr = hf
            .allowed_usages
            .contains(wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING);
        let info = format!("{info} | hdr {} shadow {}", hdr, shadow_ok);
        let (device, queue) = adapter
            .request_device(&wgpu::DeviceDescriptor {
                label: Some("virazh"),
                required_features: wgpu::Features::empty(),
                required_limits: wgpu::Limits::downlevel_webgl2_defaults(),
                ..Default::default()
            })
            .await
            .map_err(|e| format!("device: {e:?}"))?;

        let err_scope = device.push_error_scope(wgpu::ErrorFilter::Validation);
        let caps = surface.get_capabilities(&adapter);
        let mut config = surface
            .get_default_config(&adapter, width, height)
            .ok_or_else(|| "surface unsupported".to_string())?;
        let _ = &caps;
        config.width = width;
        config.height = height;
        config.present_mode = wgpu::PresentMode::Fifo;
        surface.configure(&device, &config);

        let globals_buf = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("globals"),
            size: std::mem::size_of::<Globals>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("globals"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            }],
        });
        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("globals"),
            layout: &bgl,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: globals_buf.as_entire_binding(),
            }],
        });

        // ---- procedural detail textures (generated once on the CPU)
        let (micro_view, noise_view) = make_detail_textures(&device, &queue);
        let mat_view = make_mat_textures(&device, &queue);
        let rep_samp = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("rep_samp"),
            address_mode_u: wgpu::AddressMode::Repeat,
            address_mode_v: wgpu::AddressMode::Repeat,
            address_mode_w: wgpu::AddressMode::Repeat,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            ..Default::default()
        });
        // ---- sun shadow map
        let shadow_tex_gpu = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("shadow"),
            size: wgpu::Extent3d {
                width: SHADOW_SIZE,
                height: SHADOW_SIZE,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: DEPTH_FORMAT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        let shadow_view = shadow_tex_gpu.create_view(&wgpu::TextureViewDescriptor::default());
        let shadow_samp = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("shadow_samp"),
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            address_mode_w: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            compare: Some(wgpu::CompareFunction::LessEqual),
            ..Default::default()
        });
        let tex_entry = |binding: u32| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Texture {
                sample_type: wgpu::TextureSampleType::Float { filterable: true },
                view_dimension: wgpu::TextureViewDimension::D2,
                multisampled: false,
            },
            count: None,
        };
        let bgl_full = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("globals_full"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                tex_entry(1),
                tex_entry(2),
                wgpu::BindGroupLayoutEntry {
                    binding: 3,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 4,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Depth,
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 5,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Comparison),
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 6,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2Array,
                        multisampled: false,
                    },
                    count: None,
                },
            ],
        });
        let bind_group_full = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("globals_full"),
            layout: &bgl_full,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: globals_buf.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(&micro_view) },
                wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::TextureView(&noise_view) },
                wgpu::BindGroupEntry { binding: 3, resource: wgpu::BindingResource::Sampler(&rep_samp) },
                wgpu::BindGroupEntry { binding: 4, resource: wgpu::BindingResource::TextureView(&shadow_view) },
                wgpu::BindGroupEntry { binding: 5, resource: wgpu::BindingResource::Sampler(&shadow_samp) },
                wgpu::BindGroupEntry { binding: 6, resource: wgpu::BindingResource::TextureView(&mat_view) },
            ],
        });
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("layout"),
            bind_group_layouts: &[Some(&bgl_full)],
            immediate_size: 0,
        });
        // Shadow pass: same globals buffer, but without the shadow map binding
        // (sampling the depth target while writing it in one pass is illegal).
        let bgl_shadow = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("shadow_only"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            }],
        });
        let shadow_bg = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("shadow_only"),
            layout: &bgl_shadow,
            entries: &[wgpu::BindGroupEntry { binding: 0, resource: globals_buf.as_entire_binding() }],
        });
        let shadow_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("shadow_layout"),
            bind_group_layouts: &[Some(&bgl_shadow)],
            immediate_size: 0,
        });

        let surface_fmt = config.format;
        let scene_fmt = if hdr {
            wgpu::TextureFormat::Rgba16Float
        } else {
            surface_fmt.add_srgb_suffix()
        };

        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("shaders"),
            source: wgpu::ShaderSource::Wgsl(SHADER.into()),
        });

        let depth_state = wgpu::DepthStencilState {
            format: DEPTH_FORMAT,
            depth_write_enabled: Some(false),
            depth_compare: Some(wgpu::CompareFunction::Always),
            stencil: wgpu::StencilState::default(),
            bias: wgpu::DepthBiasState::default(),
        };
        let sky_pipe = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("sky"),
            layout: Some(&layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_sky"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: Some(depth_state),
            multisample: wgpu::MultisampleState::default(),
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_sky"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: scene_fmt,
                    blend: Some(wgpu::BlendState::REPLACE),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            multiview_mask: None,
            cache: None,
        });

        let vlayout = vertex_layout();
        let world_pipe = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("world"),
            layout: Some(&layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_world"),
                compilation_options: Default::default(),
                buffers: &[Some(vlayout)],
            },
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleList,
                strip_index_format: None,
                front_face: wgpu::FrontFace::Ccw,
                cull_mode: None,
                unclipped_depth: false,
                polygon_mode: wgpu::PolygonMode::Fill,
                conservative: false,
            },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: DEPTH_FORMAT,
                depth_write_enabled: Some(true),
                depth_compare: Some(wgpu::CompareFunction::Less),
                stencil: wgpu::StencilState::default(),
                bias: wgpu::DepthBiasState::default(),
            }),
            multisample: wgpu::MultisampleState::default(),
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_world"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: scene_fmt,
                    blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            multiview_mask: None,
            cache: None,
        });

        let car_tex_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("car_tex"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });
        let xf_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("xform"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: true,
                    min_binding_size: wgpu::BufferSize::new(std::mem::size_of::<ModelUniform>() as u64),
                },
                count: None,
            }],
        });
        let model_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("model_layout"),
            bind_group_layouts: &[Some(&bgl_full), Some(&car_tex_bgl), Some(&xf_bgl)],
            immediate_size: 0,
        });
        let shadow_model_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("shadow_model_layout"),
            bind_group_layouts: &[Some(&bgl_shadow), Some(&car_tex_bgl), Some(&xf_bgl)],
            immediate_size: 0,
        });
        let make_model_pipe = |label: &str, fs_entry: &str, depth_write: bool, blend: wgpu::BlendState| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(label),
                layout: Some(&model_layout),
                vertex: wgpu::VertexState {
                    module: &shader,
                    entry_point: Some("vs_model"),
                    compilation_options: Default::default(),
                    buffers: &[Some(vertex_layout())],
                },
                primitive: wgpu::PrimitiveState {
                    topology: wgpu::PrimitiveTopology::TriangleList,
                    strip_index_format: None,
                    front_face: wgpu::FrontFace::Ccw,
                    cull_mode: None,
                    unclipped_depth: false,
                    polygon_mode: wgpu::PolygonMode::Fill,
                    conservative: false,
                },
                depth_stencil: Some(wgpu::DepthStencilState {
                    format: DEPTH_FORMAT,
                    depth_write_enabled: Some(depth_write),
                    depth_compare: Some(wgpu::CompareFunction::Less),
                    stencil: wgpu::StencilState::default(),
                    bias: wgpu::DepthBiasState::default(),
                }),
                multisample: wgpu::MultisampleState::default(),
                fragment: Some(wgpu::FragmentState {
                    module: &shader,
                    entry_point: Some(fs_entry),
                    compilation_options: Default::default(),
                    targets: &[Some(wgpu::ColorTargetState {
                        format: scene_fmt,
                        blend: Some(blend),
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                }),
                multiview_mask: None,
                cache: None,
            })
        };
        let model_pipe = make_model_pipe("model", "fs_model", true, wgpu::BlendState::REPLACE);
        let glass_pipe = make_model_pipe("model_glass", "fs_glass", false, wgpu::BlendState::ALPHA_BLENDING);

        let shadow_pipe = if shadow_ok {
            let depth_shadow = wgpu::DepthStencilState {
                format: DEPTH_FORMAT,
                depth_write_enabled: Some(true),
                depth_compare: Some(wgpu::CompareFunction::Less),
                stencil: wgpu::StencilState::default(),
                bias: wgpu::DepthBiasState { constant: 2, slope_scale: 2.0, clamp: 0.0 },
            };
            let world_shadow = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("shadow_static"),
                layout: Some(&shadow_layout),
                vertex: wgpu::VertexState {
                    module: &shader,
                    entry_point: Some("vs_shadow"),
                    compilation_options: Default::default(),
                    buffers: &[Some(vertex_layout())],
                },
                primitive: wgpu::PrimitiveState {
                    topology: wgpu::PrimitiveTopology::TriangleList,
                    strip_index_format: None,
                    front_face: wgpu::FrontFace::Ccw,
                    cull_mode: None,
                    unclipped_depth: false,
                    polygon_mode: wgpu::PolygonMode::Fill,
                    conservative: false,
                },
                depth_stencil: Some(depth_shadow.clone()),
                multisample: wgpu::MultisampleState::default(),
                fragment: None,
                multiview_mask: None,
                cache: None,
            });
            let car_shadow = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("shadow_cars"),
                layout: Some(&shadow_model_layout),
                vertex: wgpu::VertexState {
                    module: &shader,
                    entry_point: Some("vs_shadow_model"),
                    compilation_options: Default::default(),
                    buffers: &[Some(vertex_layout())],
                },
                primitive: wgpu::PrimitiveState {
                    topology: wgpu::PrimitiveTopology::TriangleList,
                    strip_index_format: None,
                    front_face: wgpu::FrontFace::Ccw,
                    cull_mode: None,
                    unclipped_depth: false,
                    polygon_mode: wgpu::PolygonMode::Fill,
                    conservative: false,
                },
                depth_stencil: Some(depth_shadow),
                multisample: wgpu::MultisampleState::default(),
                fragment: None,
                multiview_mask: None,
                cache: None,
            });
            Some((world_shadow, car_shadow))
        } else {
            None
        };
        let (shadow_pipe, shadow_model_pipe) = match shadow_pipe {
            Some((a, b)) => (Some(a), Some(b)),
            None => (None, None),
        };

        const SPRITE_ATTRS: [wgpu::VertexAttribute; 4] = [
            wgpu::VertexAttribute { format: wgpu::VertexFormat::Float32x3, offset: 0, shader_location: 0 },
            wgpu::VertexAttribute { format: wgpu::VertexFormat::Float32x2, offset: 12, shader_location: 1 },
            wgpu::VertexAttribute { format: wgpu::VertexFormat::Float32x4, offset: 20, shader_location: 2 },
            wgpu::VertexAttribute { format: wgpu::VertexFormat::Float32x2, offset: 36, shader_location: 3 },
        ];
        let sprite_layout = wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<SpriteVertex>() as u64,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: SPRITE_ATTRS.as_slice(),
        };
        let sprite_pipe = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("sprites"),
            layout: Some(&layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_sprite"),
                compilation_options: Default::default(),
                buffers: &[Some(sprite_layout)],
            },
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleList,
                strip_index_format: None,
                front_face: wgpu::FrontFace::Ccw,
                cull_mode: None,
                unclipped_depth: false,
                polygon_mode: wgpu::PolygonMode::Fill,
                conservative: false,
            },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: DEPTH_FORMAT,
                depth_write_enabled: Some(false),
                depth_compare: Some(wgpu::CompareFunction::LessEqual),
                stencil: wgpu::StencilState::default(),
                bias: wgpu::DepthBiasState::default(),
            }),
            multisample: wgpu::MultisampleState::default(),
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_sprite"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: scene_fmt,
                    blend: Some(wgpu::BlendState {
                        color: wgpu::BlendComponent {
                            src_factor: wgpu::BlendFactor::One,
                            dst_factor: wgpu::BlendFactor::OneMinusSrcAlpha,
                            operation: wgpu::BlendOperation::Add,
                        },
                        alpha: wgpu::BlendComponent {
                            src_factor: wgpu::BlendFactor::One,
                            dst_factor: wgpu::BlendFactor::OneMinusSrcAlpha,
                            operation: wgpu::BlendOperation::Add,
                        },
                    }),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            multiview_mask: None,
            cache: None,
        });

        // ---- post-processing (bloom + tonemap/grade)
        let post_tex_entry = |binding: u32| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Texture {
                sample_type: wgpu::TextureSampleType::Float { filterable: true },
                view_dimension: wgpu::TextureViewDimension::D2,
                multisampled: false,
            },
            count: None,
        };
        let post_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("post"),
            entries: &[
                post_tex_entry(0),
                post_tex_entry(1),
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 3,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
            ],
        });
        let post_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("post_layout"),
            bind_group_layouts: &[Some(&bgl), Some(&post_bgl)],
            immediate_size: 0,
        });
        let make_post_pipe = |label: &str, fs_entry: &str, target_fmt: wgpu::TextureFormat| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(label),
                layout: Some(&post_layout),
                vertex: wgpu::VertexState {
                    module: &shader,
                    entry_point: Some("vs_post"),
                    compilation_options: Default::default(),
                    buffers: &[],
                },
                primitive: wgpu::PrimitiveState::default(),
                depth_stencil: None,
                multisample: wgpu::MultisampleState::default(),
                fragment: Some(wgpu::FragmentState {
                    module: &shader,
                    entry_point: Some(fs_entry),
                    compilation_options: Default::default(),
                    targets: &[Some(wgpu::ColorTargetState {
                        format: target_fmt,
                        blend: Some(wgpu::BlendState::REPLACE),
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                }),
                multiview_mask: None,
                cache: None,
            })
        };
        let bloom_fmt = if hdr { wgpu::TextureFormat::Rgba16Float } else { wgpu::TextureFormat::Rgba8Unorm };
        let ldr_fmt = if is_srgb_format(surface_fmt) { surface_fmt } else { wgpu::TextureFormat::Rgba8Unorm };
        let bright_pipe = make_post_pipe("post_bright", "fs_bright", bloom_fmt);
        let blur_pipe = make_post_pipe("post_blur", "fs_blur", bloom_fmt);
        let post_pipe = make_post_pipe("post_composite", "fs_post", ldr_fmt);
        let fx_pipe = make_post_pipe("post_fxaa", "fs_fxaa", surface_fmt);
        let encode_linear = !is_srgb_format(surface_fmt);
        let post = make_post_targets(&device, &queue, &post_bgl, scene_fmt, bloom_fmt, ldr_fmt, width, height, encode_linear);

        let xf_buf = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("xform"),
            size: XF_STRIDE * XF_SLOTS as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let xf_bg = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("xform"),
            layout: &xf_bgl,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                    buffer: &xf_buf,
                    offset: 0,
                    size: wgpu::BufferSize::new(std::mem::size_of::<ModelUniform>() as u64),
                }),
            }],
        });

        let depth = make_depth(&device, width, height);
        let static_vb = make_buffer(&device, 4, wgpu::BufferUsages::VERTEX);
        let static_ib = make_buffer(&device, 4, wgpu::BufferUsages::INDEX);
        let dyn_cap_v = 4096usize;
        let dyn_cap_i = 12288usize;
        let dyn_vb = make_buffer(
            &device,
            (dyn_cap_v * std::mem::size_of::<Vertex>()) as u64,
            wgpu::BufferUsages::VERTEX,
        );
        let dyn_ib = make_buffer(&device, (dyn_cap_i * 4) as u64, wgpu::BufferUsages::INDEX);
        let sprite_cap_v = 4096usize;
        let sprite_vb = make_buffer(
            &device,
            (sprite_cap_v * std::mem::size_of::<SpriteVertex>()) as u64,
            wgpu::BufferUsages::VERTEX,
        );
        if let Some(err) = err_scope.pop().await {
            return Err(format!("render init validation: {err}"));
        }

        Ok(Self {
            surface,
            device,
            queue,
            config,
            depth,
            bind_group,
            bind_group_full,
            mat_view,
            shadow_bg,
            globals_buf,
            sky_pipe,
            world_pipe,
            shadow_view,
            shadow_pipe,
            shadow_model_pipe,
            shadow_vp: Mat4::IDENTITY,
            shadow_center: Vec3::ZERO,
            shadow_drawn: false,
            shadow_ok,
            quality: 2,
            hd: false,
            frame_no: 0,
            hdr,
            static_vb,
            static_ib,
            static_count: 0,
            track_len: virazh_sim::track::TRACK_LEN,
            theme: Track::coast().theme,
            dyn_vb,
            dyn_ib,
            dyn_cap_v,
            dyn_cap_i,
            car_tex_bgl,
            model_pipe,
            glass_pipe,
            sprite_pipe,
            sprite_vb,
            sprite_cap_v,
            sprite_scratch: Vec::new(),
            post_bgl,
            bright_pipe,
            blur_pipe,
            post_pipe,
            fx_pipe,
            post,
            encode_linear,
            xf_buf,
            xf_bg,
            cars: Vec::new(),
            info,
        })
        }
    }

    pub fn has_car(&self, id: u32) -> bool {
        self.cars.iter().any(|(k, _)| *k == id)
    }

    /// Uploads a parsed `.vcar` model + sRGB basecolor texture + linear detail map (normal/rough | metal).
    pub fn load_car(&mut self, id: u32, vcar: &[u8], rgba: &[u8], w: u32, h: u32, detail: &[u8], dw: u32, dh: u32) -> Result<(), String> {
        let data = parse_vcar(vcar)?;
        if w == 0 || h == 0 || rgba.len() < (w as usize) * (h as usize) * 4 {
            return Err("bad car texture".into());
        }
        let mut parts = Vec::with_capacity(data.parts.len());
        let mut pivots = [Vec3::new(0.0, 0.33, 0.0); 4];
        for (pi, part) in data.parts.iter().enumerate() {
            if (2..6).contains(&pi) {
                pivots[pi - 2] = part.pivot;
            }
            let vbytes = bytemuck::cast_slice::<Vertex, u8>(&part.verts);
            let ibytes = bytemuck::cast_slice::<u32, u8>(&part.indices);
            let vb = make_buffer(&self.device, vbytes.len() as u64, wgpu::BufferUsages::VERTEX);
            let ib = make_buffer(&self.device, ibytes.len() as u64, wgpu::BufferUsages::INDEX);
            if !vbytes.is_empty() {
                self.queue.write_buffer(&vb, 0, vbytes);
            }
            if !ibytes.is_empty() {
                self.queue.write_buffer(&ib, 0, ibytes);
            }
            parts.push(CarPartGpu { vb, ib, count: part.indices.len() as u32 });
        }

        let base_view = make_texture(&self.device, &self.queue, "car_tex", wgpu::TextureFormat::Rgba8UnormSrgb, rgba, w, h);
        let detail_view = if dw > 0 && dh > 0 && detail.len() >= (dw as usize) * (dh as usize) * 4 {
            make_texture(&self.device, &self.queue, "car_detail", wgpu::TextureFormat::Rgba8Unorm, detail, dw, dh)
        } else {
            make_texture(&self.device, &self.queue, "car_detail", wgpu::TextureFormat::Rgba8Unorm, &[128, 128, 255, 0], 1, 1)
        };
        let sampler = self.device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("car_samp"),
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            address_mode_w: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            ..Default::default()
        });
        let bind_group = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("car_tex"),
            layout: &self.car_tex_bgl,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(&base_view) },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(&detail_view) },
                wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::Sampler(&sampler) },
            ],
        });
        self.cars.retain(|(k, _)| *k != id);
        let lift = data.ground_lift();
        let wheel_r = [data.wheel_radius(0), data.wheel_radius(1), data.wheel_radius(2), data.wheel_radius(3)];
        self.cars.push((id, CarGpu { parts, pivots, lift, wheel_r, bind_group }));
        Ok(())
    }

    /// 0 = low (shadows off), 1 = medium, 2 = high (shadows on), 3 = HD (quality 3 also enables HD).
    pub fn set_quality(&mut self, q: u8) {
        self.quality = q.min(3);
        self.hd = self.quality >= 3;
    }

    /// HD profile: 12-tap soft shadows refreshed every frame, sharper clearcoat,
    /// soft 9-tap bloom, higher bloom threshold and light FXAA sharpening.
    pub fn set_hd(&mut self, on: bool) {
        self.hd = on;
        if on {
            self.quality = 3;
        } else if self.quality >= 3 {
            self.quality = 2;
        }
    }

    pub fn hd(&self) -> bool {
        self.hd || self.quality >= 3
    }

    pub fn width(&self) -> u32 {
        self.config.width
    }

    pub fn height(&self) -> u32 {
        self.config.height
    }

    pub fn aspect(&self) -> f32 {
        self.config.width as f32 / self.config.height.max(1) as f32
    }

    pub fn resize(&mut self, width: u32, height: u32) {
        let w = width.max(1);
        let h = height.max(1);
        if w == self.config.width && h == self.config.height {
            return;
        }
        self.config.width = w;
        self.config.height = h;
        self.surface.configure(&self.device, &self.config);
        self.depth = make_depth(&self.device, w, h);
        let surface_fmt = self.config.format;
        let scene_fmt = if self.hdr { wgpu::TextureFormat::Rgba16Float } else { surface_fmt.add_srgb_suffix() };
        let bloom_fmt = if self.hdr { wgpu::TextureFormat::Rgba16Float } else { wgpu::TextureFormat::Rgba8Unorm };
        let ldr_fmt = if is_srgb_format(surface_fmt) { surface_fmt } else { wgpu::TextureFormat::Rgba8Unorm };
        self.post = make_post_targets(&self.device, &self.queue, &self.post_bgl, scene_fmt, bloom_fmt, ldr_fmt, w, h, self.encode_linear);
    }

    pub fn set_world(&mut self, world: &Mesh, track_len: f32) {
        let vbytes = bytemuck::cast_slice::<Vertex, u8>(&world.verts);
        let ibytes = bytemuck::cast_slice::<u32, u8>(&world.idx);
        // Keep allocations reasonable: reuse the old buffers when shrinking/growing slightly.
        if vbytes.len() as u64 > self.static_vb.size() || ibytes.len() as u64 > self.static_ib.size() {
            self.static_vb = make_buffer(&self.device, (vbytes.len() as u64).max(1024), wgpu::BufferUsages::VERTEX);
            self.static_ib = make_buffer(&self.device, (ibytes.len() as u64).max(1024), wgpu::BufferUsages::INDEX);
        }
        self.queue.write_buffer(&self.static_vb, 0, vbytes);
        self.queue.write_buffer(&self.static_ib, 0, ibytes);
        self.static_count = world.idx.len() as u32;
        self.track_len = track_len;
    }

    pub fn set_theme(&mut self, theme: Theme) {
        self.theme = theme;
    }

    fn upload_dynamic(&mut self, mesh: &Mesh) {
        if mesh.verts.is_empty() || mesh.idx.is_empty() {
            return;
        }
        if mesh.verts.len() > self.dyn_cap_v {
            self.dyn_cap_v = (mesh.verts.len() * 2).next_power_of_two();
            self.dyn_vb = make_buffer(
                &self.device,
                (self.dyn_cap_v * std::mem::size_of::<Vertex>()) as u64,
                wgpu::BufferUsages::VERTEX,
            );
        }
        if mesh.idx.len() > self.dyn_cap_i {
            self.dyn_cap_i = (mesh.idx.len() * 2).next_power_of_two();
            self.dyn_ib = make_buffer(&self.device, (self.dyn_cap_i * 4) as u64, wgpu::BufferUsages::INDEX);
        }
        self.queue
            .write_buffer(&self.dyn_vb, 0, bytemuck::cast_slice::<Vertex, u8>(&mesh.verts));
        self.queue
            .write_buffer(&self.dyn_ib, 0, bytemuck::cast_slice::<u32, u8>(&mesh.idx));
    }

    #[allow(clippy::too_many_arguments)]
    pub fn render(&mut self, cam: &Camera, time: f32, nitro: f32, speed: f32, dynamic: &Mesh, car_instances: &[CarRender], sprites: &[Sprite]) {
        if self.config.width == 0 || self.config.height == 0 {
            return;
        }
        let eye = cam.eye;
        let target = cam.target;
        let fwd = (target - eye).normalize_or_zero();
        let right = fwd.cross(Vec3::Y).normalize_or_zero();
        let up0 = right.cross(fwd).normalize_or_zero();
        let (sr, cr) = cam.roll.sin_cos();
        let up = up0 * cr + right * sr;
        let roll_right = right * cr - up0 * sr;

        let view = look_at_rh(eye, target, up);
        let proj = perspective_rh(cam.fov_y.max(0.2), cam.aspect.max(0.1), 0.12, 900.0);
        let vp = proj * view;

        let th = self.theme;
        let sun = Vec3::from_array(th.sun_dir).normalize();
        // nitro adds a hot tint; lightning flashes are deterministic per theme
        let nitro_k = nitro.clamp(0.0, 1.0);
        let mut flash = 0.0f32;
        if th.lightning > 0.0 {
            let c = (time * 0.31).fract();
            let a = (1.0 - (c / 0.07).min(1.0)).max(0.0);
            let b = (1.0 - ((c - 0.10).abs() / 0.035).min(1.0)).max(0.0);
            flash = th.lightning * (a + 0.6 * b);
        }
        // Shadow camera: snapped to a 16m grid ahead of the camera so the static
        // depth pass only re-renders when the box moves or every 3rd frame.
        let fh = Vec3::new(fwd.x, 0.0, fwd.z).normalize_or_zero();
        let cam_c = eye + fh * 48.0;
        // Snap the shadow box along the light's right/up axes to a whole number of shadow-map
        // texels (128 texels = 15 m). The step stays coarse like the old 16 m grid, but the
        // texel grid is identical before and after a jump, so static shadows do not shimmer.
        let up_l = if sun.y.abs() > 0.95 { Vec3::Z } else { Vec3::Y };
        let lr = up_l.cross(sun).normalize_or_zero();
        let lu = sun.cross(lr);
        let texel = 2.0 * SHADOW_RADIUS / SHADOW_SIZE as f32;
        let snap = texel * 128.0;
        let sc = lr * ((cam_c.dot(lr) / snap).round() * snap)
            + lu * ((cam_c.dot(lu) / snap).round() * snap)
            + sun * ((cam_c.dot(sun) / 0.5).round() * 0.5);
        self.frame_no = self.frame_no.wrapping_add(1);
        let hd = self.hd();
        let shadows_on = self.shadow_ok && self.quality > 0;
        let shadow_moved = !self.shadow_drawn || (sc - self.shadow_center).length_squared() > 1.0;
        let shadow_refresh = shadows_on && (shadow_moved || hd || self.frame_no % 3 == 0);
        if shadow_refresh {
            let lv = look_at_rh(sc + sun * 170.0, sc, up_l);
            let lp = orthographic_rh(-SHADOW_RADIUS, SHADOW_RADIUS, -SHADOW_RADIUS, SHADOW_RADIUS, 1.0, 360.0);
            self.shadow_vp = lp * lv;
            self.shadow_center = sc;
            self.shadow_drawn = true;
        }
        let shadow_par = [
            if shadows_on { 1.0 } else { 0.0 },
            1.0 / SHADOW_SIZE as f32,
            0.0010,
            0.88,
        ];
        // Sun screen position for volumetric shafts + glint in the composite pass.
        let sun_clip = vp * (eye + sun * 500.0).extend(1.0);
        let mut sun_uv = [0.0f32, 0.0f32];
        let mut sun_vis = 0.0f32;
        if sun_clip.w > 0.001 {
            let nx = sun_clip.x / sun_clip.w;
            let ny = sun_clip.y / sun_clip.w;
            sun_uv = [nx * 0.5 + 0.5, 0.5 - ny * 0.5];
            let facing = fwd.dot(sun).max(0.0);
            if nx.abs() < 1.35 && ny.abs() < 1.35 && sun.y > -0.03 {
                let low_hz = if sun.y < 0.04 { ((sun.y + 0.03) / 0.07).clamp(0.0, 1.0) } else { 1.0 };
                sun_vis = (facing * 1.4).min(1.0) * low_hz;
            }
        }
        let r3 = |v: [f32; 3], w: f32| [v[0], v[1], v[2], w];
        let globals = Globals {
            view_proj: vp.to_cols_array_2d(),
            cam_right: [roll_right.x, roll_right.y, roll_right.z, cam.aspect],
            cam_up: [up.x, up.y, up.z, 0.0],
            cam_fwd: [fwd.x, fwd.y, fwd.z, (cam.fov_y * 0.5).tan()],
            cam_pos: [eye.x, eye.y, eye.z, 1.0],
            sun_dir: [sun.x, sun.y, sun.z, 0.0],
            fog_color: [th.fog_col[0], th.fog_col[1], th.fog_col[2] + 0.05 * nitro_k, 1.0],
            params: [time, th.fog[0], th.fog[1], nitro_k],
            tint: [0.26 * nitro_k, 0.05 * nitro_k, 0.12 * nitro_k, nitro_k],
            sky_zen: r3(th.sky_zen, th.night),
            sky_hi: r3(th.sky_hi, th.clouds),
            sky_lo: r3(th.sky_lo, th.synth_sun),
            sky_hor: r3(th.sky_hor, th.aurora),
            sun_col: r3(th.sun_col, th.wet),
            water_d: r3(th.water_d, th.neon_band),
            water_s: r3(th.water_s, th.coral),
            road_c: r3(th.road_c, th.sun_power),
            neon_a: r3(th.neon_a, flash),
            neon_b: r3(th.neon_b, 0.0),
            extra_c: [
                self.track_len,
                if matches!(th.biome, Biome::Snow) { 1.0 } else { 0.0 },
                if matches!(th.biome, Biome::Snow) {
                    0.0
                } else if th.lightning > 0.3 || (th.night > 0.55 && th.wet > 0.7) {
                    th.wet.clamp(0.0, 1.0)
                } else {
                    0.0
                },
                if hd { 1.0 } else { 0.0 },
            ],
            shadow_vp: self.shadow_vp.to_cols_array_2d(),
            shadow_par,
        };
        self.queue
            .write_buffer(&self.globals_buf, 0, bytemuck::bytes_of(&globals));
        self.upload_dynamic(dynamic);

        // Per-frame post uniforms: bright/blur passes don't care about fx, composite does.
        self.queue.write_buffer(
            &self.post.comp_u,
            0,
            bytemuck::bytes_of(&PostU {
                dir: self.post.comp_dir,
                fx: [speed.clamp(0.0, 1.2), nitro_k, if hd { 1.0 } else { 0.0 }, EXPOSURE],
                sun: [sun_uv[0], sun_uv[1], sun_vis, time],
            }),
        );

        // Expand particle sprites into camera-facing quads (two triangles each).
        self.sprite_scratch.clear();
        for sp in sprites {
            let rx = roll_right * sp.size;
            let uy = up * sp.size;
            let p = sp.pos;
            let corners = [
                (p - rx - uy, [0.0f32, 1.0f32]),
                (p - rx + uy, [0.0, 0.0]),
                (p + rx + uy, [1.0, 0.0]),
                (p + rx - uy, [1.0, 1.0]),
            ];
            let vert = |(pos, uv): (Vec3, [f32; 2])| SpriteVertex {
                pos: pos.to_array(),
                uv,
                color: sp.color,
                seed: [sp.seed, sp.wisp],
            };
            let (a, b, c, d) = (corners[0], corners[1], corners[2], corners[3]);
            self.sprite_scratch.extend_from_slice(&[vert(a), vert(b), vert(c), vert(a), vert(c), vert(d)]);
        }
        if !self.sprite_scratch.is_empty() {
            if self.sprite_scratch.len() > self.sprite_cap_v {
                self.sprite_cap_v = (self.sprite_scratch.len() * 2).next_power_of_two();
                self.sprite_vb = make_buffer(
                    &self.device,
                    (self.sprite_cap_v * std::mem::size_of::<SpriteVertex>()) as u64,
                    wgpu::BufferUsages::VERTEX,
                );
            }
            self.queue
                .write_buffer(&self.sprite_vb, 0, bytemuck::cast_slice(&self.sprite_scratch));
        }

        // Pack per-part transforms (body + 4 wheels) into the dynamic uniform buffer.
        let mut xf_bytes = vec![0u8; XF_SLOTS * XF_STRIDE as usize];
        let mut draws: Vec<(usize, usize)> = Vec::new();
        let mut slot = 0usize;
        for cr in car_instances {
            if slot + 5 > XF_SLOTS {
                break;
            }
            let Some(ci) = self.cars.iter().position(|(id, _)| *id == cr.car_id) else {
                continue;
            };
            let pivots = self.cars[ci].1.pivots;
            let lift = self.cars[ci].1.lift;
            let wheel_r = self.cars[ci].1.wheel_r;
            let model = cr.model * Mat4::from_translation(Vec3::new(0.0, lift, 0.0));
            let mut put = |s: usize, m: Mat4, extra: [f32; 4]| {
                let u = ModelUniform { model: m.to_cols_array_2d(), extra };
                let b = bytemuck::bytes_of(&u);
                let o = s * XF_STRIDE as usize;
                xf_bytes[o..o + b.len()].copy_from_slice(b);
            };
            put(slot, model, cr.paint);
            for i in 0..4 {
                let steer = if i < 2 { cr.steer * 0.42 } else { 0.0 };
                let radius = wheel_r[i].max(0.16);
                let local = Mat4::from_translation(pivots[i])
                    * Mat4::from_rotation_y(steer)
                    * Mat4::from_rotation_x(cr.spin / radius);
                put(slot + 1 + i, model * local, cr.rim);
            }
            draws.push((ci, slot));
            slot += 5;
        }
        if !draws.is_empty() {
            self.queue.write_buffer(&self.xf_buf, 0, &xf_bytes);
        }

        let frame = match self.surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(t) | wgpu::CurrentSurfaceTexture::Suboptimal(t) => t,
            wgpu::CurrentSurfaceTexture::Outdated => {
                self.surface.configure(&self.device, &self.config);
                return;
            }
            _ => return,
        };
        let view_tex = frame.texture.create_view(&wgpu::TextureViewDescriptor::default());
        let mut enc = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("frame") });
        let off = |s: usize| (s as u32) * (XF_STRIDE as u32);
        if shadow_refresh {
            if let (Some(sp), Some(sm)) = (self.shadow_pipe.as_ref(), self.shadow_model_pipe.as_ref()) {
                let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("shadow"),
                    color_attachments: &[],
                    depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                        view: &self.shadow_view,
                        depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Clear(1.0), store: wgpu::StoreOp::Store }),
                        stencil_ops: None,
                    }),
                    timestamp_writes: None,
                    occlusion_query_set: None,
                    multiview_mask: None,
                });
                pass.set_bind_group(0, &self.shadow_bg, &[]);
                pass.set_pipeline(sp);
                if self.static_count > 0 {
                    pass.set_vertex_buffer(0, self.static_vb.slice(..));
                    pass.set_index_buffer(self.static_ib.slice(..), wgpu::IndexFormat::Uint32);
                    pass.draw_indexed(0..self.static_count, 0, 0..1);
                }
                if !draws.is_empty() {
                    pass.set_pipeline(sm);
                    for &(ci, base) in &draws {
                        let car = &self.cars[ci].1;
                        pass.set_bind_group(1, &car.bind_group, &[]);
                        let body = &car.parts[0];
                        if body.count > 0 {
                            pass.set_bind_group(2, &self.xf_bg, &[off(base)]);
                            pass.set_vertex_buffer(0, body.vb.slice(..));
                            pass.set_index_buffer(body.ib.slice(..), wgpu::IndexFormat::Uint32);
                            pass.draw_indexed(0..body.count, 0, 0..1);
                        }
                        for w in 0..4 {
                            let p = &car.parts[2 + w];
                            if p.count == 0 {
                                continue;
                            }
                            pass.set_bind_group(2, &self.xf_bg, &[off(base + 1 + w)]);
                            pass.set_vertex_buffer(0, p.vb.slice(..));
                            pass.set_index_buffer(p.ib.slice(..), wgpu::IndexFormat::Uint32);
                            pass.draw_indexed(0..p.count, 0, 0..1);
                        }
                    }
                }
            }
        }
        {
            let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("main"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &self.post.scene_view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color {
                            r: 0.05,
                            g: 0.03,
                            b: 0.12,
                            a: 1.0,
                        }),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &self.depth.view,
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Clear(1.0),
                        store: wgpu::StoreOp::Store,
                    }),
                    stencil_ops: None,
                }),
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            pass.set_bind_group(0, &self.bind_group_full, &[]);
            pass.set_pipeline(&self.sky_pipe);
            pass.draw(0..3, 0..1);
            pass.set_pipeline(&self.world_pipe);
            if self.static_count > 0 {
                pass.set_vertex_buffer(0, self.static_vb.slice(..));
                pass.set_index_buffer(self.static_ib.slice(..), wgpu::IndexFormat::Uint32);
                pass.draw_indexed(0..self.static_count, 0, 0..1);
            }
            if !dynamic.idx.is_empty() {
                pass.set_vertex_buffer(0, self.dyn_vb.slice(..));
                pass.set_index_buffer(self.dyn_ib.slice(..), wgpu::IndexFormat::Uint32);
                pass.draw_indexed(0..dynamic.idx.len() as u32, 0, 0..1);
            }
            if !draws.is_empty() {
                pass.set_pipeline(&self.model_pipe);
                for &(ci, base) in &draws {
                    let car = &self.cars[ci].1;
                    pass.set_bind_group(1, &car.bind_group, &[]);
                    let body = &car.parts[0];
                    if body.count > 0 {
                        pass.set_bind_group(2, &self.xf_bg, &[off(base)]);
                        pass.set_vertex_buffer(0, body.vb.slice(..));
                        pass.set_index_buffer(body.ib.slice(..), wgpu::IndexFormat::Uint32);
                        pass.draw_indexed(0..body.count, 0, 0..1);
                    }
                    for w in 0..4 {
                        let p = &car.parts[2 + w];
                        if p.count == 0 {
                            continue;
                        }
                        pass.set_bind_group(2, &self.xf_bg, &[off(base + 1 + w)]);
                        pass.set_vertex_buffer(0, p.vb.slice(..));
                        pass.set_index_buffer(p.ib.slice(..), wgpu::IndexFormat::Uint32);
                        pass.draw_indexed(0..p.count, 0, 0..1);
                    }
                }
                pass.set_pipeline(&self.glass_pipe);
                for &(ci, base) in &draws {
                    let car = &self.cars[ci].1;
                    let glass = &car.parts[1];
                    if glass.count == 0 {
                        continue;
                    }
                    pass.set_bind_group(1, &car.bind_group, &[]);
                    pass.set_bind_group(2, &self.xf_bg, &[off(base)]);
                    pass.set_vertex_buffer(0, glass.vb.slice(..));
                    pass.set_index_buffer(glass.ib.slice(..), wgpu::IndexFormat::Uint32);
                    pass.draw_indexed(0..glass.count, 0, 0..1);
                }
            }
            if !self.sprite_scratch.is_empty() {
                pass.set_pipeline(&self.sprite_pipe);
                pass.set_vertex_buffer(0, self.sprite_vb.slice(..));
                pass.draw(0..self.sprite_scratch.len() as u32, 0..1);
            }
        }
        // ---- post-processing chain: bright -> blur H/V x2 -> composite
        let run_post = |enc: &mut wgpu::CommandEncoder, target: &wgpu::TextureView, pipe: &wgpu::RenderPipeline, bg: &wgpu::BindGroup, globals_bg: &wgpu::BindGroup, clear: bool| {
            let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("post"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: target,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: if clear { wgpu::LoadOp::Clear(wgpu::Color::BLACK) } else { wgpu::LoadOp::Load },
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            pass.set_bind_group(0, globals_bg, &[]);
            pass.set_bind_group(1, bg, &[]);
            pass.set_pipeline(pipe);
            pass.draw(0..3, 0..1);
        };
        run_post(&mut enc, &self.post.bloom_views[0], &self.bright_pipe, &self.post.bright_bg, &self.bind_group, true);
        run_post(&mut enc, &self.post.bloom_views[1], &self.blur_pipe, &self.post.h1_bg, &self.bind_group, true);
        run_post(&mut enc, &self.post.bloom_views[2], &self.blur_pipe, &self.post.v1_bg, &self.bind_group, true);
        run_post(&mut enc, &self.post.bloom_views[1], &self.blur_pipe, &self.post.h2_bg, &self.bind_group, true);
        run_post(&mut enc, &self.post.bloom_views[0], &self.blur_pipe, &self.post.v2_bg, &self.bind_group, true);
        run_post(&mut enc, &self.post.ldr_view, &self.post_pipe, &self.post.comp_bg, &self.bind_group, true);
        run_post(&mut enc, &view_tex, &self.fx_pipe, &self.post.fx_bg, &self.bind_group, true);
        self.queue.submit(Some(enc.finish()));
        self.queue.present(frame);
    }
}

fn make_texture(device: &wgpu::Device, queue: &wgpu::Queue, label: &str, format: wgpu::TextureFormat, data: &[u8], w: u32, h: u32) -> wgpu::TextureView {
    let mips = if w.is_power_of_two() && h.is_power_of_two() { w.min(h).trailing_zeros() } else { 0 };
    let tex = device.create_texture(&wgpu::TextureDescriptor {
        label: Some(label),
        size: wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
        mip_level_count: mips + 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
        texture_binding_view_dimension: None,
    });
    let mut level: Vec<u8> = data[..(w * h * 4) as usize].to_vec();
    let (mut lw, mut lh) = (w, h);
    for level_idx in 0..=mips {
        queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &tex,
                mip_level: level_idx,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            &level,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(lw * 4),
                rows_per_image: Some(lh),
            },
            wgpu::Extent3d { width: lw, height: lh, depth_or_array_layers: 1 },
        );
        if level_idx < mips {
            level = downsample_rgba(&level, lw, lh);
            lw = (lw / 2).max(1);
            lh = (lh / 2).max(1);
        }
    }
    tex.create_view(&wgpu::TextureViewDescriptor::default())
}

fn make_target_view(device: &wgpu::Device, label: &str, format: wgpu::TextureFormat, w: u32, h: u32) -> wgpu::TextureView {
    let tex = device.create_texture(&wgpu::TextureDescriptor {
        label: Some(label),
        size: wgpu::Extent3d { width: w.max(1), height: h.max(1), depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
        view_formats: &[],
        texture_binding_view_dimension: None,
    });
    tex.create_view(&wgpu::TextureViewDescriptor::default())
}

fn make_post_u(device: &wgpu::Device, queue: &wgpu::Queue, dir: [f32; 4]) -> wgpu::Buffer {
    let buf = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("post_u"),
        size: std::mem::size_of::<PostU>() as u64,
        usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    queue.write_buffer(&buf, 0, bytemuck::bytes_of(&PostU { dir, fx: [0.0; 4], sun: [0.0; 4] }));
    buf
}

fn make_post_bg(device: &wgpu::Device, layout: &wgpu::BindGroupLayout, t0: &wgpu::TextureView, t1: &wgpu::TextureView, samp: &wgpu::Sampler, buf: &wgpu::Buffer) -> wgpu::BindGroup {
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("post_bg"),
        layout,
        entries: &[
            wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(t0) },
            wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(t1) },
            wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::Sampler(samp) },
            wgpu::BindGroupEntry { binding: 3, resource: buf.as_entire_binding() },
        ],
    })
}

#[allow(clippy::too_many_arguments)]
fn make_post_targets(device: &wgpu::Device, queue: &wgpu::Queue, layout: &wgpu::BindGroupLayout, scene_fmt: wgpu::TextureFormat, bloom_fmt: wgpu::TextureFormat, ldr_fmt: wgpu::TextureFormat, w: u32, h: u32, encode_linear: bool) -> PostTargets {
    let scene_view = make_target_view(device, "scene", scene_fmt, w, h);
    let ldr_view = make_target_view(device, "ldr", ldr_fmt, w, h);
    let bw = (w / 4).max(1);
    let bh = (h / 4).max(1);
    let a = make_target_view(device, "bloom_a", bloom_fmt, bw, bh);
    let b = make_target_view(device, "bloom_b", bloom_fmt, bw, bh);
    let c = make_target_view(device, "bloom_c", bloom_fmt, bw, bh);
    let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
        label: Some("post_samp"),
        address_mode_u: wgpu::AddressMode::ClampToEdge,
        address_mode_v: wgpu::AddressMode::ClampToEdge,
        address_mode_w: wgpu::AddressMode::ClampToEdge,
        mag_filter: wgpu::FilterMode::Linear,
        min_filter: wgpu::FilterMode::Linear,
        ..Default::default()
    });
    let tx = 1.0 / bw as f32;
    let ty = 1.0 / bh as f32;
    let bright_u = make_post_u(device, queue, [0.0, 0.0, 0.86, 0.0]);
    let h1_u = make_post_u(device, queue, [tx * 1.5, 0.0, 0.0, 0.0]);
    let v1_u = make_post_u(device, queue, [0.0, ty * 1.5, 0.0, 0.0]);
    let h2_u = make_post_u(device, queue, [tx * 2.6, 0.0, 0.0, 0.0]);
    let v2_u = make_post_u(device, queue, [0.0, ty * 2.6, 0.0, 0.0]);
    let comp_dir = [0.0, 0.46, 0.0, if encode_linear { 1.0 } else { 0.0 }];
    let comp_u = make_post_u(device, queue, comp_dir);
    let bright_bg = make_post_bg(device, layout, &scene_view, &b, &sampler, &bright_u);
    let h1_bg = make_post_bg(device, layout, &a, &a, &sampler, &h1_u);
    let v1_bg = make_post_bg(device, layout, &b, &b, &sampler, &v1_u);
    let h2_bg = make_post_bg(device, layout, &c, &c, &sampler, &h2_u);
    let v2_bg = make_post_bg(device, layout, &b, &b, &sampler, &v2_u);
    let comp_bg = make_post_bg(device, layout, &scene_view, &a, &sampler, &comp_u);
    let fx_u = make_post_u(device, queue, [1.0 / w.max(1) as f32, 1.0 / h.max(1) as f32, 0.0, 0.0]);
    let fx_bg = make_post_bg(device, layout, &ldr_view, &ldr_view, &sampler, &fx_u);
    PostTargets { scene_view, ldr_view, comp_u, comp_dir, bloom_views: [a, b, c], bright_bg, h1_bg, v1_bg, h2_bg, v2_bg, comp_bg, fx_bg }
}

// ---- procedural tileable detail textures (GPU): micro normal/cavity + noise channels ----
fn thash(x: i32, y: i32, seed: u32) -> f32 {
    let mut h = (x as u32).wrapping_mul(0x27d4_eb2d)
        ^ (y as u32).wrapping_mul(0x1656_67b1)
        ^ seed.wrapping_mul(0x9e37_79b9);
    h ^= h >> 15;
    h = h.wrapping_mul(0x2c1b_3c6d);
    h ^= h >> 12;
    h = h.wrapping_mul(0x297a_2d39);
    h ^= h >> 15;
    (h & 0x00ff_ffff) as f32 / 16_777_215.0
}

// Periodic value noise on [0, period) lattice.
fn tnoise(u: f32, v: f32, period: i32, seed: u32) -> f32 {
    let x = u * period as f32;
    let y = v * period as f32;
    let x0 = x.floor() as i32;
    let y0 = y.floor() as i32;
    let fx = x - x0 as f32;
    let fy = y - y0 as f32;
    let sx = fx * fx * (3.0 - 2.0 * fx);
    let sy = fy * fy * (3.0 - 2.0 * fy);
    let w = |i: i32| i.rem_euclid(period);
    let a = thash(w(x0), w(y0), seed);
    let b = thash(w(x0 + 1), w(y0), seed);
    let c = thash(w(x0), w(y0 + 1), seed);
    let d = thash(w(x0 + 1), w(y0 + 1), seed);
    (a + (b - a) * sx) + ((c + (d - c) * sx) - (a + (b - a) * sx)) * sy
}

fn tfbm(u: f32, v: f32, base: i32, oct: u32, seed: u32) -> f32 {
    let mut s = 0.0f32;
    let mut amp = 0.5f32;
    let mut p = base;
    let mut norm = 0.0f32;
    for o in 0..oct {
        s += tnoise(u, v, p, seed.wrapping_add(o * 17)) * amp;
        norm += amp;
        amp *= 0.5;
        p *= 2;
    }
    s / norm
}

fn make_detail_textures(device: &wgpu::Device, queue: &wgpu::Queue) -> (wgpu::TextureView, wgpu::TextureView) {
    const N: usize = 256;
    let inv = 1.0 / N as f32;
    let mut micro = vec![0u8; N * N * 4];
    let mut noise = vec![0u8; N * N * 4];
    let height = |u: f32, v: f32| -> f32 {
        let f = tfbm(u, v, 4, 5, 11);
        let r = 1.0 - (tfbm(u, v, 8, 4, 71).mul_add(2.0, -1.0)).abs();
        let c = tfbm(u, v, 16, 3, 133);
        f * 0.58 + r * r * 0.27 + c * 0.15
    };
    for y in 0..N {
        for x in 0..N {
            let u = x as f32 * inv;
            let v = y as f32 * inv;
            let h0 = height(u, v);
            let hx = height(u + inv, v);
            let hy = height(u, v + inv);
            let nx = (h0 - hx) * 9.0;
            let ny = (h0 - hy) * 9.0;
            let l = (nx * nx + ny * ny + 1.0).sqrt();
            let nXn = nx / l;
            let nYn = ny / l;
            let cav = (h0 * 1.25 + 0.12).clamp(0.0, 1.0);
            let rough = tfbm(u, v, 12, 4, 211);
            let i = (y * N + x) * 4;
            micro[i] = ((nXn * 0.5 + 0.5) * 255.0).clamp(0.0, 255.0) as u8;
            micro[i + 1] = ((nYn * 0.5 + 0.5) * 255.0).clamp(0.0, 255.0) as u8;
            micro[i + 2] = (rough * 255.0).clamp(0.0, 255.0) as u8;
            micro[i + 3] = (cav * 255.0).clamp(0.0, 255.0) as u8;
            let r = tfbm(u, v, 3, 5, 301);
            let g = tfbm(u, v, 10, 4, 401);
            let b = tfbm(u, v, 24, 3, 501);
            let a = tfbm(u, v, 56, 3, 601);
            noise[i] = (r * 255.0).clamp(0.0, 255.0) as u8;
            noise[i + 1] = (g * 255.0).clamp(0.0, 255.0) as u8;
            noise[i + 2] = (b * 255.0).clamp(0.0, 255.0) as u8;
            noise[i + 3] = (a * 255.0).clamp(0.0, 255.0) as u8;
        }
    }
    let mv = make_texture(device, queue, "micro_tex", wgpu::TextureFormat::Rgba8Unorm, &micro, N as u32, N as u32);
    let nv = make_texture(device, queue, "noise_tex", wgpu::TextureFormat::Rgba8Unorm, &noise, N as u32, N as u32);
    (mv, nv)
}

/// Builds the 2D array texture of CC0 PBR detail layers (one mip chain per layer).
fn make_mat_textures(device: &wgpu::Device, queue: &wgpu::Queue) -> wgpu::TextureView {
    let (w, h, layers) = texpack::take_pack();
    let n = layers.len() as u32;
    let mips = w.min(h).trailing_zeros();
    let tex = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("mat_detail"),
        size: wgpu::Extent3d { width: w, height: h, depth_or_array_layers: n },
        mip_level_count: mips + 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8Unorm,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
        texture_binding_view_dimension: None,
    });
    for (layer_idx, orig) in layers.into_iter().enumerate() {
        let mut level = orig;
        let (mut lw, mut lh) = (w, h);
        for level_idx in 0..=mips {
            queue.write_texture(
                wgpu::TexelCopyTextureInfo {
                    texture: &tex,
                    mip_level: level_idx,
                    origin: wgpu::Origin3d { x: 0, y: 0, z: layer_idx as u32 },
                    aspect: wgpu::TextureAspect::All,
                },
                &level,
                wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(lw * 4),
                    rows_per_image: Some(lh),
                },
                wgpu::Extent3d { width: lw, height: lh, depth_or_array_layers: 1 },
            );
            if level_idx < mips {
                level = downsample_rgba(&level, lw, lh);
                lw = (lw / 2).max(1);
                lh = (lh / 2).max(1);
            }
        }
    }
    tex.create_view(&wgpu::TextureViewDescriptor {
        label: Some("mat_detail_view"),
        dimension: Some(wgpu::TextureViewDimension::D2Array),
        ..Default::default()
    })
}

fn downsample_rgba(src: &[u8], w: u32, h: u32) -> Vec<u8> {
    let nw = (w / 2).max(1);
    let nh = (h / 2).max(1);
    let mut out = vec![0u8; (nw * nh * 4) as usize];
    for y in 0..nh {
        for x in 0..nw {
            let mut acc = [0u32; 4];
            for dy in 0..2 {
                for dx in 0..2 {
                    let sx = (x * 2 + dx).min(w - 1);
                    let sy = (y * 2 + dy).min(h - 1);
                    let i = ((sy * w + sx) * 4) as usize;
                    for c in 0..4 {
                        acc[c] += src[i + c] as u32;
                    }
                }
            }
            let o = ((y * nw + x) * 4) as usize;
            for c in 0..4 {
                out[o + c] = (acc[c] / 4) as u8;
            }
        }
    }
    out
}

fn look_at_rh(eye: Vec3, target: Vec3, up: Vec3) -> Mat4 {
    let f = (target - eye).normalize_or_zero();
    let s = f.cross(up).normalize_or_zero();
    let u = s.cross(f);
    Mat4::from_cols(
        Vec4::new(s.x, u.x, -f.x, 0.0),
        Vec4::new(s.y, u.y, -f.y, 0.0),
        Vec4::new(s.z, u.z, -f.z, 0.0),
        Vec4::new(-s.dot(eye), -u.dot(eye), f.dot(eye), 1.0),
    )
}

fn orthographic_rh(left: f32, right: f32, bottom: f32, top: f32, near: f32, far: f32) -> Mat4 {
    let rl = 1.0 / (right - left);
    let tb = 1.0 / (top - bottom);
    let nf = 1.0 / (near - far);
    Mat4::from_cols(
        Vec4::new(2.0 * rl, 0.0, 0.0, 0.0),
        Vec4::new(0.0, 2.0 * tb, 0.0, 0.0),
        Vec4::new(0.0, 0.0, nf, 0.0),
        Vec4::new(-(right + left) * rl, -(top + bottom) * tb, near * nf, 1.0),
    )
}

fn perspective_rh(fov_y: f32, aspect: f32, near: f32, far: f32) -> Mat4 {
    let f = 1.0 / (fov_y * 0.5).tan();
    Mat4::from_cols(
        Vec4::new(f / aspect, 0.0, 0.0, 0.0),
        Vec4::new(0.0, f, 0.0, 0.0),
        Vec4::new(0.0, 0.0, far / (near - far), -1.0),
        Vec4::new(0.0, 0.0, near * far / (near - far), 0.0),
    )
}

/// Convenience for the game crate: model matrix from a track-space basis.
pub fn basis_matrix(pos: Vec3, right: Vec3, up: Vec3, fwd: Vec3) -> Mat4 {
    Mat4::from_cols(
        right.extend(0.0),
        up.extend(0.0),
        fwd.extend(0.0),
        pos.extend(1.0),
    )
}

/// Rotates a basis around its own axes (yaw around up, pitch around right, roll around fwd).
pub fn rotated_basis(right: Vec3, up: Vec3, fwd: Vec3, yaw: f32, pitch: f32, roll: f32) -> (Vec3, Vec3, Vec3) {
    // yaw around up
    let (sy, cy) = yaw.sin_cos();
    let r1 = right * cy - fwd * sy;
    let f1 = fwd * cy + right * sy;
    // pitch around right
    let (sp, cp) = pitch.sin_cos();
    let u2 = up * cp + f1 * sp;
    let f2 = f1 * cp - up * sp;
    // roll around fwd
    let (sr, cr) = roll.sin_cos();
    let r3 = r1 * cr + u2 * sr;
    let u3 = u2 * cr - r1 * sr;
    (r3, u3, f2)
}

/// Keeps `Vec4` import used for downstream helpers.
pub fn _unused(_: Vec4) {}
