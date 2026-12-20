/** Runtime bindings shared by generated TypeGPU support modules and programs. */

import { Vec2f, Vec2i, Vec2u, Vec3f, Vec3u, Vec4f } from "./typegpu-types";
import {
  GPUBindGroup,
  GPUBindGroupEntry,
  GPUBindGroupLayout,
  GPUBindGroupLayoutEntry,
  GPUBlendComponent,
  GPUBlendState,
  GPUBuffer,
  GPUColorTargetState,
  GPUCommandEncoder,
  GPUComputePipeline,
  GPUComputePipelineDescriptor,
  GPUDepthStencilState,
  GPUDevice,
  GPUFragmentState,
  GPUPipelineLayout,
  GPUQuerySet,
  GPUQueue,
  GPURenderPassEncoder,
  GPURenderPipeline,
  GPURenderPipelineDescriptor,
  GPUSampler,
  GPUSamplerDescriptor,
  GPUShaderStage,
  GPUShaderModule,
  GPUSubpassPassLayout,
  GPUSubpassRenderPassEncoder,
  GPUBufferUsage,
  GPUMapMode,
  GPUTextureView,
  GPUTexture,
  GPUVertexAttribute,
  GPUVertexBufferLayout,
} from "./webgpu";

function authorTrap(rule: string, method: string, values: string): void {
  print(`${rule} ${method} ${values} (author)`);
  unreachable();
}

function appendBytes(target: u8[], source: u8[]): void {
  let index: i32 = 0;
  while (index < source.length) {
    target.push(source[index]);
    index += 1;
  }
}

function textureComponentBytes(format: GPUTextureFormat): u32 {
  if (format == "rgba8unorm") return 1;
  if (format == "rgba16float") return 2;
  if (format == "r32float" || format == "rgba32float") return 4;
  authorTrap("TX9", "writeTexturePixels", `format=${format} is not supported`);
  return 0;
}

function textureChannelCount(format: GPUTextureFormat): u32 {
  return format == "r32float" ? 1 : 4;
}

function appendTextureComponent(bytes: u8[], format: GPUTextureFormat, value: f32): void {
  if (format == "rgba8unorm") {
    const clamped: f32 = Math.min(1.0, Math.max(0.0, value as f64)) as f32;
    bytes.push(Math.floor((clamped * 255.0 + 0.5) as f64) as u8);
    return;
  }
  if (format == "rgba16float") {
    appendBytes(bytes, Context.bytesOf<f16>(value as f16));
    return;
  }
  appendBytes(bytes, Context.bytesOf<f32>(value));
}

/**
 * Uploads raw bytes into mip level 0 of a texture, over its full extent and one layer.
 * When a write covers more than one row, a `bytesPerRow` below 256 traps with TX9.
 */
export function writeTextureBytes(
  queue: GPUQueue,
  texture: GPUTexture,
  bytes: u8[],
  bytesPerRow: u32,
  width: u32,
  height: u32,
): void {
  if (height > 1 && bytesPerRow < 256) {
    authorTrap("TX9", "writeTextureBytes", `bytesPerRow=${bytesPerRow} height=${height}`);
  }
  queue.writeTexture(
    { texture },
    bytes,
    { offset: 0, bytesPerRow, rowsPerImage: height },
    { width, height, depthOrArrayLayers: 1 },
  );
}

/**
 * Encodes `pixels` in row-major order into the texture's format and uploads them.
 * `rgba8unorm` scales each channel to a byte, and a float format stores the channel in its own
 * float type.
 * A pixel count other than `width * height`, or a format outside that set, traps with TX9.
 */
export function writeTexturePixels(
  queue: GPUQueue,
  texture: GPUTexture,
  pixels: Vec4f[],
  width: u32,
  height: u32,
): void {
  const pixelCount: u32 = width * height;
  if ((pixels.length as u32) != pixelCount) {
    authorTrap("TX9", "writeTexturePixels", `pixels=${pixels.length} width=${width} height=${height}`);
  }
  const format: GPUTextureFormat = texture.format;
  const componentBytes: u32 = textureComponentBytes(format);
  const channels: u32 = textureChannelCount(format);
  const rowBytes: u32 = width * channels * componentBytes;
  const bytesPerRow: u32 = height > 1 ? ((rowBytes + 255) / 256) * 256 : rowBytes;
  const bytes: u8[] = [];
  let y: u32 = 0;
  while (y < height) {
    let x: u32 = 0;
    while (x < width) {
      const pixel: Vec4f = pixels[(y * width + x) as i32];
      appendTextureComponent(bytes, format, pixel.x);
      if (channels == 4) {
        appendTextureComponent(bytes, format, pixel.y);
        appendTextureComponent(bytes, format, pixel.z);
        appendTextureComponent(bytes, format, pixel.w);
      }
      x += 1;
    }
    let padding: u32 = rowBytes;
    while (padding < bytesPerRow) {
      bytes.push(0);
      padding += 1;
    }
    y += 1;
  }
  writeTextureBytes(queue, texture, bytes, bytesPerRow, width, height);
}

/** A fragment input at the current pixel. The host value represents that pixel. */
export class InputAttachment<T> {
  // The generator reads the sample type from this marker.
  private values: T[] = [];
  constructor(private pixel: Vec4f) {}

  load(): Vec4f {
    return this.pixel;
  }
}

/**
 * A sampled 2d texture binding. In WGSL it becomes `texture_2d<T>`, where `T` is `f32`.
 * The host body reads the `Vec4f[]` image the constructor takes, so a kernel also runs on the host.
 */
export class Texture2d<T> {
  // The generator reads this zero-length marker to recover T from the typed HIR.
  private values: T[];
  private pixels: Vec4f[];
  private width: u32;
  private height: u32;

  constructor(pixels: Vec4f[], width: u32, height: u32) {
    this.values = [];
    this.pixels = pixels;
    this.width = width;
    this.height = height;
  }

  dimensions(): Vec2u {
    return new Vec2u(this.width, this.height);
  }

  load(coords: Vec2i, level: u32): Vec4f {
    if (level != 0) {
      authorTrap("TX3", "load", `level=${level} is not supported`);
    }
    if (coords.x < 0 || coords.y < 0
      || (coords.x as u32) >= this.width || (coords.y as u32) >= this.height) {
      return new Vec4f(0.0, 0.0, 0.0, 0.0);
    }
    const pixel: u32 = (coords.y as u32) * this.width + (coords.x as u32);
    return this.pixels[pixel as i32];
  }

  /**
   * Samples level zero with nearest filtering and the sampler's U and V address modes.
   * Unsupported filters, comparison samplers, and other levels trap with TX3.
   */
  sampleLevel(sampler: Sampler, uv: Vec2f, level: f32): Vec4f {
    if (!sampler.isNearest()) {
      authorTrap("TX3", "sampleLevel", "filterMode is not nearest");
    }
    if (level != 0.0) {
      authorTrap("TX3", "sampleLevel", `level=${level} is not supported`);
    }
    if (this.width == 0 || this.height == 0) {
      return new Vec4f(0.0, 0.0, 0.0, 0.0);
    }
    let x: i32 = Math.floor((uv.x * (this.width as f32)) as f64) as i32;
    let y: i32 = Math.floor((uv.y * (this.height as f32)) as f64) as i32;
    x = addressTexel(x, this.width as i32, sampler.addressModeU);
    y = addressTexel(y, this.height as i32, sampler.addressModeV);
    return this.load(new Vec2i(x, y), 0);
  }

  sample(sampler: Sampler, uv: Vec2f): Vec4f {
    if (!sampler.isNearest()) {
      authorTrap("TX3", "sample", "filterMode is not nearest");
    }
    return this.sampleLevel(sampler, uv, 0.0);
  }

  /**
   * Samples with explicit coordinate gradients on the GPU.
   * The host ignores the gradients and samples level zero with nearest filtering.
   * Other filters trap with TX3 on the host.
   */
  sampleGrad(sampler: Sampler, uv: Vec2f, ddx: Vec2f, ddy: Vec2f): Vec4f {
    if (!sampler.isNearest()) {
      authorTrap("TX3", "sampleGrad", "filterMode is not nearest");
    }
    return this.sampleLevel(sampler, uv, 0.0);
  }

  store(coords: Vec2i, value: Vec4f): void {
    authorTrap("TX3", "store", "is not legal on Texture2d");
  }
}

/** A `texture_depth_2d` binding backed by a row-major depth image on the host. */
export class TextureDepth2d {
  constructor(private depths: f32[], private width: u32, private height: u32) {}

  dimensions(): Vec2u {
    return new Vec2u(this.width, this.height);
  }

  load(coords: Vec2i, level: u32): f32 {
    if (level != 0) {
      authorTrap("TX16", "TextureDepth2d.load", `level=${level} is not supported`);
    }
    if (coords.x < 0 || coords.y < 0
      || (coords.x as u32) >= this.width || (coords.y as u32) >= this.height) {
      return 0.0;
    }
    const index: u32 = (coords.y as u32) * this.width + (coords.x as u32);
    return this.depths[index as i32];
  }

  /** Compares level-zero depths and filters the resulting zeros and ones. */
  sampleCompareLevel(sampler: ComparisonSampler, uv: Vec2f, reference: f32): f32 {
    if (this.width == 0 || this.height == 0) return 0.0;
    const u: f32 = uv.x * (this.width as f32);
    const v: f32 = uv.y * (this.height as f32);
    if (sampler.filter == "nearest") {
      return this.compareTexel(Math.floor(u as f64) as i32, Math.floor(v as f64) as i32, sampler, reference);
    }

    const texelX: f32 = u - 0.5;
    const texelY: f32 = v - 0.5;
    const x: i32 = Math.floor(texelX as f64) as i32;
    const y: i32 = Math.floor(texelY as f64) as i32;
    const wx: f32 = texelX - (x as f32);
    const wy: f32 = texelY - (y as f32);
    const topLeft = this.compareTexel(x, y, sampler, reference);
    const topRight = this.compareTexel(x + 1, y, sampler, reference);
    const bottomLeft = this.compareTexel(x, y + 1, sampler, reference);
    const bottomRight = this.compareTexel(x + 1, y + 1, sampler, reference);
    const top: f32 = topLeft * (1.0 - wx) + topRight * wx;
    const bottom: f32 = bottomLeft * (1.0 - wx) + bottomRight * wx;
    return top * (1.0 - wy) + bottom * wy;
  }

  /** Uses the same level-zero comparison as `sampleCompareLevel` on the host. */
  sampleCompare(sampler: ComparisonSampler, uv: Vec2f, reference: f32): f32 {
    return this.sampleCompareLevel(sampler, uv, reference);
  }

  private compareTexel(x: i32, y: i32, sampler: ComparisonSampler, reference: f32): f32 {
    const coords = new Vec2i(
      addressTexel(x, this.width as i32, sampler.addressModeU),
      addressTexel(y, this.height as i32, sampler.addressModeV),
    );
    return compareDepth(sampler.compare, reference, this.load(coords, 0));
  }
}

/** A `texture_depth_cube` binding backed by six row-major depth faces on the host. */
export class TextureDepthCube {
  constructor(private depths: f32[], private size: u32) {}

  dimensions(): Vec2u {
    return new Vec2u(this.size, this.size);
  }

  /** Compares the nearest level-zero texel on the face selected by the direction. */
  sampleCompareLevel(sampler: ComparisonSampler, direction: Vec3f, reference: f32): f32 {
    if (sampler.filter == "linear") {
      authorTrap("TX20", "TextureDepthCube.sampleCompareLevel", "filter=linear is not supported");
    }
    const x = direction.x;
    const y = direction.y;
    const z = direction.z;
    if (this.size == 0 || (x == 0.0 && y == 0.0 && z == 0.0)) return 0.0;

    const ax: f32 = Math.abs(x as f64) as f32;
    const ay: f32 = Math.abs(y as f64) as f32;
    const az: f32 = Math.abs(z as f64) as f32;
    let face: u32;
    let sc: f32;
    let tc: f32;
    let major: f32;
    if (ax >= ay && ax >= az) {
      face = x > 0.0 ? 0 : 1;
      sc = x > 0.0 ? -z : z;
      tc = -y;
      major = ax;
    } else if (ay >= az) {
      face = y > 0.0 ? 2 : 3;
      sc = x;
      tc = y > 0.0 ? z : -z;
      major = ay;
    } else {
      face = z > 0.0 ? 4 : 5;
      sc = z > 0.0 ? x : -x;
      tc = -y;
      major = az;
    }

    const u: f32 = (sc / major + 1.0) * 0.5;
    const v: f32 = (tc / major + 1.0) * 0.5;
    const size = this.size;
    const px: i32 = addressTexel(Math.floor((u * (size as f32)) as f64) as i32, size as i32, "clamp-to-edge");
    const py: i32 = addressTexel(Math.floor((v * (size as f32)) as f64) as i32, size as i32, "clamp-to-edge");
    const index: u32 = (face * size + (py as u32)) * size + (px as u32);
    return compareDepth(sampler.compare, reference, this.depths[index as i32]);
  }

  /** Uses the same level-zero comparison as `sampleCompareLevel` on the host. */
  sampleCompare(sampler: ComparisonSampler, direction: Vec3f, reference: f32): f32 {
    if (sampler.filter == "linear") {
      authorTrap("TX20", "TextureDepthCube.sampleCompare", "filter=linear is not supported");
    }
    return this.sampleCompareLevel(sampler, direction, reference);
  }
}

function compareDepth(compare: GPUCompareFunction, reference: f32, depth: f32): f32 {
  if (compare == "less") return reference < depth ? 1.0 : 0.0;
  if (compare == "equal") return reference == depth ? 1.0 : 0.0;
  if (compare == "less-equal") return reference <= depth ? 1.0 : 0.0;
  if (compare == "greater") return reference > depth ? 1.0 : 0.0;
  if (compare == "not-equal") return reference != depth ? 1.0 : 0.0;
  if (compare == "greater-equal") return reference >= depth ? 1.0 : 0.0;
  return compare == "always" ? 1.0 : 0.0;
}

/** Applies an address mode to an integer texel coordinate. */
function addressTexel(t: i32, extent: i32, mode: GPUAddressMode): i32 {
  if (mode == "repeat") return ((t % extent) + extent) % extent;
  if (mode == "mirror-repeat") {
    const period: i32 = 2 * extent;
    const m: i32 = ((t % period) + period) % period;
    return m < extent ? m : period - 1 - m;
  }
  if (t < 0) return 0;
  return t >= extent ? extent - 1 : t;
}

/**
 * A sampler binding. In WGSL it becomes `sampler`.
 * The host sampler carries its filter and U and V address modes, which default to clamp-to-edge.
 * Unsupported filters and comparison samplers trap with TX3 inside a sample call.
 */
export class Sampler {
  constructor(
    private filterMode: string,
    public addressModeU: GPUAddressMode = "clamp-to-edge",
    public addressModeV: GPUAddressMode = "clamp-to-edge",
  ) {}

  isNearest(): boolean {
    return this.filterMode == "nearest";
  }
}

/** A `sampler_comparison` binding with a compare function, filter, and U and V address modes. */
export class ComparisonSampler {
  constructor(
    public compare: GPUCompareFunction,
    public filter: GPUFilterMode,
    public addressModeU: GPUAddressMode = "clamp-to-edge",
    public addressModeV: GPUAddressMode = "clamp-to-edge",
  ) {}
}

/**
 * Creates a host sampler with the descriptor's U and V address modes.
 * Nearest minification and magnification filters permit level-zero samples.
 * Other filters or a compare descriptor produce a sampler that traps with TX3 on a sample call.
 */
export function samplerFromDescriptor(descriptor: GPUSamplerDescriptor): Sampler {
  if (descriptor.compare == undefined && descriptor.minFilter == "nearest" && descriptor.magFilter == "nearest") {
    return new Sampler("nearest", descriptor.addressModeU, descriptor.addressModeV);
  }
  return new Sampler("non-nearest", descriptor.addressModeU, descriptor.addressModeV);
}

/** Creates a host comparison sampler from the descriptor's compare, magnification, and U and V modes. */
export function comparisonSamplerFromDescriptor(descriptor: GPUSamplerDescriptor): ComparisonSampler {
  if (descriptor.compare != undefined) {
    const filter: GPUFilterMode = descriptor.magFilter == "linear" ? "linear" : "nearest";
    return new ComparisonSampler(descriptor.compare, filter, descriptor.addressModeU, descriptor.addressModeV);
  }
  authorTrap("TX17", "comparisonSamplerFromDescriptor", "descriptor is missing compare");
  return new ComparisonSampler("never", "nearest");
}

/**
 * The storage-texture format markers. Each one names the WGSL format of a storage texture
 * wrapper through the wrapper's `F` type argument, and carries no value of its own.
 */
export class Rgba8unorm {}
export class Rgba16float {}
export class R32float {}
export class Rgba32float {}

/**
 * A write-only storage texture binding. In WGSL it becomes `texture_storage_2d<F, write>`.
 * Its layout entry access is `write-only`, so a `load` call traps with TX11, and a `store`
 * outside the extent writes nothing.
 */
export class StorageTexture2d<F> {
  private values: Vec4f[];
  // The generator reads this zero-length marker to recover F from the typed HIR.
  private formats: F[];
  private width: u32;
  private height: u32;

  constructor(values: Vec4f[], width: u32, height: u32) {
    this.values = values;
    this.formats = [];
    this.width = width;
    this.height = height;
  }

  load(coords: Vec2i): Vec4f {
    authorTrap("TX11", "StorageTexture2d.load", "access=write-only");
    return new Vec4f(0.0, 0.0, 0.0, 0.0);
  }

  store(coords: Vec2i, value: Vec4f): void {
    if (coords.x < 0 || coords.y < 0
      || (coords.x as u32) >= this.width || (coords.y as u32) >= this.height) {
      return;
    }
    const pixel: i32 = ((coords.y as u32) * this.width + (coords.x as u32)) as i32;
    if (pixel == this.values.length) {
      this.values.push(value);
    } else {
      this.values[pixel] = value;
    }
  }
}

/**
 * A read-only storage texture binding. In WGSL it becomes `texture_storage_2d<F, read>`.
 * Its layout entry access is `read-only`, it declares no `store`, and a `load` outside the
 * extent returns a zero `Vec4f`.
 */
export class ReadStorageTexture2d<F> {
  private values: Vec4f[];
  // The generator reads this zero-length marker to recover F from the typed HIR.
  private formats: F[];
  private width: u32;
  private height: u32;

  constructor(values: Vec4f[], width: u32, height: u32) {
    this.values = values;
    this.formats = [];
    this.width = width;
    this.height = height;
  }

  load(coords: Vec2i): Vec4f {
    if (coords.x < 0 || coords.y < 0
      || (coords.x as u32) >= this.width || (coords.y as u32) >= this.height) {
      return new Vec4f(0.0, 0.0, 0.0, 0.0);
    }
    const pixel: i32 = ((coords.y as u32) * this.width + (coords.x as u32)) as i32;
    return this.values[pixel];
  }

  dimensions(): Vec2u {
    return new Vec2u(this.width, this.height);
  }
}

/**
 * A read-write storage texture binding. In WGSL it becomes
 * `texture_storage_2d<F, read_write>`.
 * A format outside the r32 set needs the device feature `texture-formats-tier2`, and an access
 * outside the extent reads a zero `Vec4f` or writes nothing.
 */
export class ReadWriteStorageTexture2d<F> {
  private values: Vec4f[];
  // The generator reads this zero-length marker to recover F from the typed HIR.
  private formats: F[];
  private width: u32;
  private height: u32;

  constructor(values: Vec4f[], width: u32, height: u32) {
    this.values = values;
    this.formats = [];
    this.width = width;
    this.height = height;
  }

  load(coords: Vec2i): Vec4f {
    if (coords.x < 0 || coords.y < 0
      || (coords.x as u32) >= this.width || (coords.y as u32) >= this.height) {
      return new Vec4f(0.0, 0.0, 0.0, 0.0);
    }
    const pixel: i32 = ((coords.y as u32) * this.width + (coords.x as u32)) as i32;
    return this.values[pixel];
  }

  store(coords: Vec2i, value: Vec4f): void {
    if (coords.x < 0 || coords.y < 0
      || (coords.x as u32) >= this.width || (coords.y as u32) >= this.height) {
      return;
    }
    const pixel: i32 = ((coords.y as u32) * this.width + (coords.x as u32)) as i32;
    if (pixel == this.values.length) {
      this.values.push(value);
    } else {
      this.values[pixel] = value;
    }
  }

  dimensions(): Vec2u {
    return new Vec2u(this.width, this.height);
  }
}

/**
 * A sampled 2d array texture binding. In WGSL it becomes `texture_2d_array<T>`.
 * `load` takes a layer index, `dimensions()` reports the width and the height only, and
 * `sample`, `sampleLevel`, and `store` trap with TX3.
 */
export class Texture2dArray<T> {
  // The generator reads this zero-length marker to recover T from the typed HIR.
  private values: T[];
  private pixels: Vec4f[];
  private width: u32;
  private height: u32;
  private layers: u32;

  constructor(pixels: Vec4f[], width: u32, height: u32, layers: u32) {
    this.values = [];
    this.pixels = pixels;
    this.width = width;
    this.height = height;
    this.layers = layers;
  }

  load(coords: Vec2i, layer: i32, level: u32): Vec4f {
    if (level != 0) {
      authorTrap("TX3", "Texture2dArray.load", `level=${level} is not supported`);
    }
    if (coords.x < 0 || coords.y < 0 || layer < 0
      || (coords.x as u32) >= this.width || (coords.y as u32) >= this.height
      || (layer as u32) >= this.layers) {
      return new Vec4f(0.0, 0.0, 0.0, 0.0);
    }
    const pixel: u32 = ((layer as u32) * this.height + (coords.y as u32)) * this.width
      + (coords.x as u32);
    return this.pixels[pixel as i32];
  }

  sampleLevel(sampler: Sampler, uv: Vec2f, level: f32): Vec4f {
    authorTrap("TX3", "Texture2dArray.sampleLevel", "is not legal on an array sampled texture");
    return new Vec4f(0.0, 0.0, 0.0, 0.0);
  }

  sample(sampler: Sampler, uv: Vec2f): Vec4f {
    authorTrap("TX3", "Texture2dArray.sample", "is not legal on an array sampled texture");
    return new Vec4f(0.0, 0.0, 0.0, 0.0);
  }

  store(coords: Vec2i, layer: i32, value: Vec4f): void {
    authorTrap("TX3", "Texture2dArray.store", "is not legal on a sampled texture");
  }

  dimensions(): Vec2u {
    return new Vec2u(this.width, this.height);
  }
}

/**
 * A read-only storage array texture binding. In WGSL it becomes
 * `texture_storage_2d_array<F, read>`.
 * `load` takes a layer index and returns a zero `Vec4f` outside the extent, and a `store` call
 * traps with TX13.
 */
export class ReadStorageTexture2dArray<F> {
  private values: Vec4f[];
  // The generator reads this zero-length marker to recover F from the typed HIR.
  private formats: F[];
  private width: u32;
  private height: u32;
  private layers: u32;

  constructor(values: Vec4f[], width: u32, height: u32, layers: u32) {
    this.values = values;
    this.formats = [];
    this.width = width;
    this.height = height;
    this.layers = layers;
  }

  load(coords: Vec2i, layer: i32): Vec4f {
    if (coords.x < 0 || coords.y < 0 || layer < 0
      || (coords.x as u32) >= this.width || (coords.y as u32) >= this.height
      || (layer as u32) >= this.layers) {
      return new Vec4f(0.0, 0.0, 0.0, 0.0);
    }
    const pixel: i32 = (
      ((layer as u32) * this.height + (coords.y as u32)) * this.width + (coords.x as u32)
    ) as i32;
    return this.values[pixel];
  }

  store(coords: Vec2i, layer: i32, value: Vec4f): void {
    authorTrap("TX13", "ReadStorageTexture2dArray.store", "access=read-only");
  }
}

/**
 * A write-only storage array texture binding. In WGSL it becomes
 * `texture_storage_2d_array<F, write>`.
 * `store` takes a layer index and writes nothing outside the extent, and a `load` call traps
 * with TX13.
 */
export class WriteStorageTexture2dArray<F> {
  private values: Vec4f[];
  // The generator reads this zero-length marker to recover F from the typed HIR.
  private formats: F[];
  private width: u32;
  private height: u32;
  private layers: u32;

  constructor(values: Vec4f[], width: u32, height: u32, layers: u32) {
    this.values = values;
    this.formats = [];
    this.width = width;
    this.height = height;
    this.layers = layers;
  }

  load(coords: Vec2i, layer: i32): Vec4f {
    authorTrap("TX13", "WriteStorageTexture2dArray.load", "access=write-only");
    return new Vec4f(0.0, 0.0, 0.0, 0.0);
  }

  store(coords: Vec2i, layer: i32, value: Vec4f): void {
    if (coords.x < 0 || coords.y < 0 || layer < 0
      || (coords.x as u32) >= this.width || (coords.y as u32) >= this.height
      || (layer as u32) >= this.layers) {
      return;
    }
    const pixel: i32 = (
      ((layer as u32) * this.height + (coords.y as u32)) * this.width + (coords.x as u32)
    ) as i32;
    if (pixel == this.values.length) {
      this.values.push(value);
    } else {
      this.values[pixel] = value;
    }
  }
}

/**
 * A typed GPU buffer whose indices and counts are elements, never bytes.
 * `elementSize` is the schema's stride, so element `i` starts at `i * elementSize`.
 * The class owns the `GPUBuffer`, and `dispose()` releases it.
 */
export class Buffer<T> {
  constructor(public buffer: GPUBuffer, public elementSize: u32, public count: u32, public usage: u64) {}

  write(queue: GPUQueue, elementIndex: u32, bytes: u8[]): void {
    if ((this.usage & GPUBufferUsage.COPY_DST) == 0) {
      authorTrap("BF10", "Buffer.write", `usage=${this.usage}`);
    }
    const byteLength: u32 = bytes.length as u32;
    const remainder: u32 = byteLength % this.elementSize;
    if (remainder != 0) {
      authorTrap("BF8", "Buffer.write", `byteLength=${byteLength} elementSize=${this.elementSize} remainder=${remainder}`);
    }
    const elementCount: u32 = byteLength / this.elementSize;
    if (elementIndex > this.count || elementCount > this.count - elementIndex) {
      authorTrap("BF8", "Buffer.write", `elementIndex=${elementIndex} elementCount=${elementCount} count=${this.count}`);
    }
    const byteOffset: u64 = (elementIndex as u64) * (this.elementSize as u64);
    if (byteOffset % 4 != 0 || byteLength % 4 != 0) {
      authorTrap("BF2", "Buffer.write", `byteOffset=${byteOffset} byteLength=${byteLength}`);
    }
    queue.writeBuffer(
      this.buffer,
      byteOffset,
      bytes,
    );
  }

  writeOne(queue: GPUQueue, elementIndex: u32, bytes: u8[]): void {
    if ((this.usage & GPUBufferUsage.COPY_DST) == 0) {
      authorTrap("BF10", "Buffer.writeOne", `usage=${this.usage}`);
    }
    const byteLength: u32 = bytes.length as u32;
    if (byteLength != this.elementSize) {
      authorTrap("BF8", "Buffer.writeOne", `elementIndex=${elementIndex} byteLength=${byteLength} elementSize=${this.elementSize}`);
    }
    if (elementIndex >= this.count) {
      authorTrap("BF8", "Buffer.writeOne", `elementIndex=${elementIndex} elementCount=1 count=${this.count}`);
    }
    const byteOffset: u64 = (elementIndex as u64) * (this.elementSize as u64);
    if (byteOffset % 4 != 0 || byteLength % 4 != 0) {
      authorTrap("BF2", "Buffer.writeOne", `byteOffset=${byteOffset} byteLength=${byteLength}`);
    }
    queue.writeBuffer(
      this.buffer,
      byteOffset,
      bytes,
    );
  }

  patch(queue: GPUQueue, elementIndex: u32, fieldOffset: u32, bytes: u8[]): void {
    if ((this.usage & GPUBufferUsage.COPY_DST) == 0) {
      authorTrap("BF10", "Buffer.patch", `usage=${this.usage}`);
    }
    const byteLength: u32 = bytes.length as u32;
    if (elementIndex >= this.count) {
      authorTrap("EG2", "Buffer.patch", `elementIndex=${elementIndex} elementCount=1 count=${this.count}`);
    }
    if (fieldOffset > this.elementSize || byteLength > this.elementSize - fieldOffset) {
      authorTrap("EG2", "Buffer.patch", `fieldOffset=${fieldOffset} byteLength=${byteLength} elementSize=${this.elementSize}`);
    }
    const byteOffset: u64 = (elementIndex as u64) * (this.elementSize as u64) + (fieldOffset as u64);
    if (byteOffset % 4 != 0 || byteLength % 4 != 0) {
      authorTrap("BF2", "Buffer.patch", `byteOffset=${byteOffset} byteLength=${byteLength}`);
    }
    queue.writeBuffer(
      this.buffer,
      byteOffset,
      bytes,
    );
  }

  copyTo(
    encoder: GPUCommandEncoder,
    target: Buffer<T>,
    elementIndex: u32,
    elementCount: u32,
  ): void {
    if (elementIndex > this.count || elementCount > this.count - elementIndex) {
      authorTrap("BF8", "Buffer.copyTo", `elementIndex=${elementIndex} elementCount=${elementCount} count=${this.count}`);
    }
    if (elementCount > target.count) {
      authorTrap("BF8", "Buffer.copyTo", `targetCount=${target.count} elementCount=${elementCount} elementSize=${this.elementSize}`);
    }
    const byteOffset: u64 = (elementIndex as u64) * (this.elementSize as u64);
    const byteLength: u64 = (elementCount as u64) * (this.elementSize as u64);
    if (byteOffset % 4 != 0 || byteLength % 4 != 0) {
      authorTrap("BF8", "Buffer.copyTo", `byteOffset=${byteOffset} byteLength=${byteLength}`);
    }
    encoder.copyBufferToBuffer(
      this.buffer,
      byteOffset,
      target.buffer,
      0,
      byteLength,
    );
  }

  async read(device: GPUDevice, elementIndex: u32, elementCount: u32): Promise<u8[]> {
    if ((this.usage & GPUBufferUsage.COPY_SRC) == 0) {
      authorTrap("BF10", "Buffer.read", `usage=${this.usage}`);
    }
    if (elementIndex > this.count || elementCount > this.count - elementIndex) {
      authorTrap("BF9", "Buffer.read", `elementIndex=${elementIndex} elementCount=${elementCount} count=${this.count}`);
    }
    const byteOffset: u64 = (elementIndex as u64) * (this.elementSize as u64);
    const byteLength: u64 = (elementCount as u64) * (this.elementSize as u64);
    if (byteOffset % 4 != 0 || byteLength % 4 != 0) {
      authorTrap("BF9", "Buffer.read", `byteOffset=${byteOffset} byteLength=${byteLength}`);
    }
    const staging: Buffer<T> = createBuffer(
      device,
      this.elementSize,
      elementCount,
      GPUBufferUsage.MAP_READ + GPUBufferUsage.COPY_DST,
      "typegpu-read-staging",
    );
    using encoder = device.createCommandEncoderDefault();
    this.copyTo(encoder, staging, elementIndex, elementCount);
    using command = encoder.finishDefault();
    device.queue.submit([command]);
    if (!await staging.handle().mapAsync(GPUMapMode.READ, 0, byteLength)) {
      staging.dispose();
      authorTrap("BF9", "Buffer.read", `elementIndex=${elementIndex} elementCount=${elementCount} count=${this.count}`);
    }
    const bytes: u8[] = readBuffer(staging, 0, elementCount);
    staging.handle().unmap();
    staging.dispose();
    return bytes;
  }

  async readOne(device: GPUDevice, elementIndex: u32): Promise<u8[]> {
    if (elementIndex >= this.count) {
      authorTrap("BF9", "Buffer.readOne", `elementIndex=${elementIndex} elementCount=1 count=${this.count}`);
    }
    return await this.read(device, elementIndex, 1);
  }

  handle(): GPUBuffer {
    return this.buffer;
  }

  dispose(): void {
    this.buffer.dispose();
  }

  [Symbol.dispose](): void {
    this.dispose();
  }
}

/**
 * Copies `elementCount` elements out of a buffer the caller already mapped with `mapAsync`.
 * A range past the end traps with BF8. Decode the bytes with `Context.fromBytes`.
 */
export function readBuffer<T>(
  readback: Buffer<T>,
  elementIndex: u32,
  elementCount: u32,
): u8[] {
  if (elementIndex > readback.count || elementCount > readback.count - elementIndex) {
    authorTrap("BF8", "readBuffer", `elementIndex=${elementIndex} elementCount=${elementCount} count=${readback.count}`);
  }
  if (elementCount == 0) return [];
  const offset = (elementIndex as u64) * (readback.elementSize as u64);
  const length = (elementCount as u64) * (readback.elementSize as u64);
  const prefix = offset % 8;
  const size = ((prefix + length + 3) / 4) * 4;
  const bytes = readback.buffer.readMappedRange(offset - prefix, size);
  if (prefix == 0 && size == length) return bytes;
  return bytes.slice(prefix as i32, (prefix + length) as i32);
}

/**
 * Copies one element out of a buffer the caller already mapped with `mapAsync`.
 * An `elementIndex` at or past the element count traps with BF8.
 */
export function readOne<T>(readback: Buffer<T>, elementIndex: u32): u8[] {
  if (elementIndex >= readback.count) {
    authorTrap("BF8", "readOne", `elementIndex=${elementIndex} elementCount=1 count=${readback.count}`);
  }
  return readBuffer(readback, elementIndex, 1);
}

/**
 * Creates a `Buffer<T>` that holds `count` elements of `elementSize` bytes each.
 * Pass the schema's stride constant as `elementSize`, never its size constant.
 * The buffer keeps `usage`, and a method whose usage flag is absent traps with BF10.
 */
export function createBuffer<T>(
  device: GPUDevice,
  elementSize: u32,
  count: u32,
  usage: u64,
  label: string,
): Buffer<T> {
  return new Buffer(
    device.createBuffer({
      size: (elementSize as u64) * (count as u64),
      usage,
      label,
    }),
    elementSize,
    count,
    usage,
  );
}

/**
 * Carries the compute builtins into a kernel.
 * The generator emits a `@builtin` parameter for each field the kernel reads and no other.
 * The host lane builds one per invocation, and a program never constructs one itself.
 */
export class ComputeInvocation {
  constructor(
    public globalId: Vec3u,
    public localId: Vec3u,
    public workgroupId: Vec3u,
    public numWorkgroups: Vec3u,
    public localIndex: u32,
  ) {}
}

/**
 * Carries the vertex builtins into a vertex kernel.
 * The generator emits `@builtin(vertex_index)` and `@builtin(instance_index)` for the fields
 * the kernel reads.
 */
export class VertexInvocation {
  constructor(public vertexIndex: u32, public instanceIndex: u32) {}
}

/**
 * Carries the fragment builtins into a fragment kernel, and `frontFacing` becomes
 * `@builtin(front_facing)`.
 * The fragment position arrives as the varyings' `position` field, never through this class.
 */
export class FragmentInvocation {
  constructor(public frontFacing: boolean) {}
}

/**
 * A uniform buffer binding. In WGSL it becomes `var<uniform> name: T`.
 * A kernel reads the value through the accessor `$`, where `T` is a schema class, a library
 * vector or matrix, or a scalar.
 */
export class Uniform<T> {
  private values: T[];

  constructor(value: T) {
    this.values = [value];
  }

  get $(): T {
    return this.values[0];
  }
}

/**
 * A read-only storage buffer binding. In WGSL it becomes `var<storage, read> name: array<T>`.
 * A kernel reads an element as `items[i]` and the element count as `length()`.
 */
export class Storage<T> {
  readonly [index: u32]: T;

  constructor(private values: T[]) {}

  get(index: u32): T {
    return this.values[index as i32];
  }

  length(): u32 {
    return this.values.length as u32;
  }
}

/**
 * A read-write storage buffer binding. In WGSL it becomes
 * `var<storage, read_write> name: array<T>`.
 * A kernel reads an element as `items[i]` and writes one as `items[i] = value`.
 */
export class MutStorage<T> {
  [index: u32]: T;

  constructor(private values: T[]) {}

  get(index: u32): T {
    return this.values[index as i32];
  }

  set(index: u32, value: T): void {
    this.values[index as i32] = value;
  }

  length(): u32 {
    return this.values.length as u32;
  }
}

/**
 * A private module variable. In WGSL it becomes `var<private> x: T = init`.
 * A kernel reads and writes it as `x.$` and `x.$ = value`, and every invocation holds its own copy.
 */
export class PrivateVar<T> {
  constructor(private value: T) {}

  get $(): T {
    return this.value;
  }

  set $(value: T) {
    this.value = value;
  }
}

/**
 * A workgroup variable. In WGSL it becomes `var<workgroup> x: T` with no initializer.
 * A kernel reads and writes it as `x.$` and `x.$ = value`, and one workgroup shares one copy.
 */
export class WorkgroupVar<T> {
  private values: T[];

  constructor() {
    this.values = [];
  }

  get $(): T {
    return this.values[0];
  }

  set $(value: T) {
    if (this.values.length == 0) {
      this.values.push(value);
    } else {
      this.values[0] = value;
    }
  }
}

/**
 * A workgroup array. In WGSL it becomes `var<workgroup> x: array<T, n>` with no initializer.
 * A kernel reads and writes an element as `x[i]`, and `length()` reports the declared `n`, not
 * the count a host run wrote.
 */
export class WorkgroupArray<T> {
  [index: u32]: T;
  private values: T[];
  private count: u32;

  constructor(count: u32) {
    this.values = [];
    this.count = count;
  }

  get(index: u32): T {
    return this.values[index as i32];
  }

  set(index: u32, value: T): void {
    if (index == (this.values.length as u32)) {
      this.values.push(value);
    } else {
      this.values[index as i32] = value;
    }
  }

  length(): u32 {
    return this.count;
  }
}

/**
 * Declares a private module variable as the initializer of a module-level `const`.
 * The generator folds `init`, and an initializer it cannot fold is a K20 diagnostic.
 */
export function privateVar<T>(init: T): PrivateVar<T> {
  return new PrivateVar(init);
}

/**
 * Declares a workgroup variable as the initializer of a module-level `const`.
 * WGSL gives a workgroup variable no initializer, so a kernel writes it before it reads it.
 */
export function workgroupVar<T>(): WorkgroupVar<T> {
  return new WorkgroupVar();
}

/**
 * Declares a workgroup array of `n` elements as the initializer of a module-level `const`.
 * `n` must be a literal, because the generator writes it into the WGSL array type.
 */
export function workgroupArray<T>(n: u32): WorkgroupArray<T> {
  return new WorkgroupArray(n);
}

/**
 * A workgroup execution and memory barrier.
 * The call is legal as a statement in a kernel body under uniform control flow, never in a helper.
 * The host body does nothing, so a kernel that reaches it is not host-runnable (CL2).
 */
export function workgroupBarrier(): void {}

/**
 * A storage memory barrier.
 * The call is legal as a statement in a kernel body under uniform control flow, never in a helper.
 * The host body does nothing, so a kernel that reaches it is not host-runnable (CL2).
 */
export function storageBarrier(): void {}

/**
 * Discards the current fragment by emitting WGSL `discard;`.
 * Call it as a statement in a fragment kernel or a helper reached only by fragment kernels.
 * Calling it on the host traps.
 */
export function discard(): void {
  authorTrap("K38", "discard", "requires a GPU fragment invocation");
}

/**
 * Returns the horizontal derivative of the value by emitting WGSL `dpdx`.
 * Pass an `f32`, `Vec2f`, `Vec3f`, or `Vec4f` value.
 * Call it under uniform control flow in a fragment kernel or a helper that only fragment kernels reach.
 * Calling it on the host traps.
 */
export function dpdx<T>(value: T): T {
  authorTrap("K40", "dpdx", "requires a GPU fragment invocation");
  return value;
}

/**
 * Returns the coarse horizontal derivative of the value by emitting WGSL `dpdxCoarse`.
 * Pass an `f32`, `Vec2f`, `Vec3f`, or `Vec4f` value.
 * Call it under uniform control flow in a fragment kernel or a helper that only fragment kernels reach.
 * Calling it on the host traps.
 */
export function dpdxCoarse<T>(value: T): T {
  authorTrap("K40", "dpdxCoarse", "requires a GPU fragment invocation");
  return value;
}

/**
 * Returns the fine horizontal derivative of the value by emitting WGSL `dpdxFine`.
 * Pass an `f32`, `Vec2f`, `Vec3f`, or `Vec4f` value.
 * Call it under uniform control flow in a fragment kernel or a helper that only fragment kernels reach.
 * Calling it on the host traps.
 */
export function dpdxFine<T>(value: T): T {
  authorTrap("K40", "dpdxFine", "requires a GPU fragment invocation");
  return value;
}

/**
 * Returns the vertical derivative of the value by emitting WGSL `dpdy`.
 * Pass an `f32`, `Vec2f`, `Vec3f`, or `Vec4f` value.
 * Call it under uniform control flow in a fragment kernel or a helper that only fragment kernels reach.
 * Calling it on the host traps.
 */
export function dpdy<T>(value: T): T {
  authorTrap("K40", "dpdy", "requires a GPU fragment invocation");
  return value;
}

/**
 * Returns the coarse vertical derivative of the value by emitting WGSL `dpdyCoarse`.
 * Pass an `f32`, `Vec2f`, `Vec3f`, or `Vec4f` value.
 * Call it under uniform control flow in a fragment kernel or a helper that only fragment kernels reach.
 * Calling it on the host traps.
 */
export function dpdyCoarse<T>(value: T): T {
  authorTrap("K40", "dpdyCoarse", "requires a GPU fragment invocation");
  return value;
}

/**
 * Returns the fine vertical derivative of the value by emitting WGSL `dpdyFine`.
 * Pass an `f32`, `Vec2f`, `Vec3f`, or `Vec4f` value.
 * Call it under uniform control flow in a fragment kernel or a helper that only fragment kernels reach.
 * Calling it on the host traps.
 */
export function dpdyFine<T>(value: T): T {
  authorTrap("K40", "dpdyFine", "requires a GPU fragment invocation");
  return value;
}

/**
 * Returns the sum of the absolute horizontal and vertical derivatives by emitting WGSL `fwidth`.
 * Pass an `f32`, `Vec2f`, `Vec3f`, or `Vec4f` value.
 * Call it under uniform control flow in a fragment kernel or a helper that only fragment kernels reach.
 * Calling it on the host traps.
 */
export function fwidth<T>(value: T): T {
  authorTrap("K40", "fwidth", "requires a GPU fragment invocation");
  return value;
}

/**
 * Returns the sum of the absolute coarse horizontal and vertical derivatives by emitting WGSL `fwidthCoarse`.
 * Pass an `f32`, `Vec2f`, `Vec3f`, or `Vec4f` value.
 * Call it under uniform control flow in a fragment kernel or a helper that only fragment kernels reach.
 * Calling it on the host traps.
 */
export function fwidthCoarse<T>(value: T): T {
  authorTrap("K40", "fwidthCoarse", "requires a GPU fragment invocation");
  return value;
}

/**
 * Returns the sum of the absolute fine horizontal and vertical derivatives by emitting WGSL `fwidthFine`.
 * Pass an `f32`, `Vec2f`, `Vec3f`, or `Vec4f` value.
 * Call it under uniform control flow in a fragment kernel or a helper that only fragment kernels reach.
 * Calling it on the host traps.
 */
export function fwidthFine<T>(value: T): T {
  authorTrap("K40", "fwidthFine", "requires a GPU fragment invocation");
  return value;
}

/**
 * The descriptor of a WGSL shell.
 * `body` holds the WGSL statements the generator inserts as the function body, and it must be
 * a string literal.
 */
@Descriptor
export class WgslShellSpec {
  body!: string;
}

/**
 * Marks a module-level function as a WGSL shell.
 * The generator writes the WGSL signature from the function's types and inserts `spec.body`,
 * and it never walks the subscript body.
 * That subscript body stays as the host implementation of the same function.
 */
export function wgslShell<F>(fn: F, spec: WgslShellSpec): WgslShellSpec {
  return spec;
}

/**
 * Adds raw WGSL text above the generated declarations of every module the program emits.
 * A program holds at most one call, at module level.
 * A lexical fence rejects `override`, a barrier, `@group`, `@binding`, and `var<`.
 */
export function wgslDeclarations(text: string): void {}

/**
 * The descriptor of a compute pipeline declaration.
 * `workgroupSize` holds the three literal workgroup dimensions.
 * `guarded` adds a hidden uniform binding that clips the kernel to the dispatched thread counts.
 */
@Descriptor
export class ComputePipelineSpec {
  workgroupSize!: FixedArray<u32, 3>;
  name?: string = "";
  guarded?: boolean = false;
}

/**
 * Declares a compute pipeline over one layout class, as a module-level `const`.
 * The generator reads the kernel from the function reference and the workgroup size from the
 * literal spec.
 * `guarded` is legal on this form only.
 */
export function computePipeline<L>(
  kernel: (res: L, ctx: ComputeInvocation) => void,
  spec: ComputePipelineSpec,
): ComputePipelineSpec {
  return { workgroupSize: spec.workgroupSize, name: spec.name, guarded: spec.guarded };
}

/**
 * Declares a compute pipeline over two layout classes, as a module-level `const`.
 * Bind group index is parameter order, so `L0` is group 0 and `L1` is group 1.
 * `guarded` on this form is a diagnostic (PI15).
 */
export function computePipeline2<L0, L1>(
  kernel: (res0: L0, res1: L1, ctx: ComputeInvocation) => void,
  spec: ComputePipelineSpec,
): ComputePipelineSpec {
  return { workgroupSize: spec.workgroupSize, name: spec.name, guarded: spec.guarded };
}

/**
 * Declares a compute pipeline over three layout classes, as a module-level `const`.
 * Bind group index is parameter order, so `L0` is group 0 and `L2` is group 2.
 * `guarded` on this form is a diagnostic (PI15).
 */
export function computePipeline3<L0, L1, L2>(
  kernel: (res0: L0, res1: L1, res2: L2, ctx: ComputeInvocation) => void,
  spec: ComputePipelineSpec,
): ComputePipelineSpec {
  return { workgroupSize: spec.workgroupSize, name: spec.name, guarded: spec.guarded };
}

/**
 * Declares a compute pipeline over four layout classes, as a module-level `const`.
 * Bind group index is parameter order, so `L0` is group 0 and `L3` is group 3.
 * `guarded` on this form is a diagnostic (PI15).
 */
export function computePipeline4<L0, L1, L2, L3>(
  kernel: (res0: L0, res1: L1, res2: L2, res3: L3, ctx: ComputeInvocation) => void,
  spec: ComputePipelineSpec,
): ComputePipelineSpec {
  return { workgroupSize: spec.workgroupSize, name: spec.name, guarded: spec.guarded };
}

function requireHostRunnable(
  method: string,
  spec: ComputePipelineSpec,
  hostRunnable: boolean,
): void {
  if (!hostRunnable) {
    authorTrap("CL2", method, `pipeline=${spec.name}`);
  }
}

function hostInvocation(
  spec: ComputePipelineSpec,
  workgroups: FixedArray<u32, 3>,
  workgroupX: u32,
  workgroupY: u32,
  workgroupZ: u32,
  localX: u32,
  localY: u32,
  localZ: u32,
): ComputeInvocation {
  return new ComputeInvocation(
    new Vec3u(
      workgroupX * spec.workgroupSize[0] + localX,
      workgroupY * spec.workgroupSize[1] + localY,
      workgroupZ * spec.workgroupSize[2] + localZ,
    ),
    new Vec3u(localX, localY, localZ),
    new Vec3u(workgroupX, workgroupY, workgroupZ),
    new Vec3u(workgroups[0], workgroups[1], workgroups[2]),
    (localZ * spec.workgroupSize[1] + localY) * spec.workgroupSize[0] + localX,
  );
}

function simulateComputeLoop<L>(
  kernel: (res: L, ctx: ComputeInvocation) => void,
  res: L,
  spec: ComputePipelineSpec,
  workgroups: FixedArray<u32, 3>,
  bounds: FixedArray<u32, 3>,
  applyBounds: boolean,
): void {
  for (let workgroupZ: u32 = 0; workgroupZ < workgroups[2]; workgroupZ += 1) {
    for (let workgroupY: u32 = 0; workgroupY < workgroups[1]; workgroupY += 1) {
      for (let workgroupX: u32 = 0; workgroupX < workgroups[0]; workgroupX += 1) {
        for (let localZ: u32 = 0; localZ < spec.workgroupSize[2]; localZ += 1) {
          for (let localY: u32 = 0; localY < spec.workgroupSize[1]; localY += 1) {
            for (let localX: u32 = 0; localX < spec.workgroupSize[0]; localX += 1) {
              const invocation: ComputeInvocation = hostInvocation(
                spec,
                workgroups,
                workgroupX,
                workgroupY,
                workgroupZ,
                localX,
                localY,
                localZ,
              );
              if (!applyBounds
                || !spec.guarded
                || (invocation.globalId.x < bounds[0]
                  && invocation.globalId.y < bounds[1]
                  && invocation.globalId.z < bounds[2])) {
                kernel(res, invocation);
              }
            }
          }
        }
      }
    }
  }
}

/**
 * Runs the kernel on the host over every invocation of `workgroups` workgroups, in row-major order.
 * Fill the wrappers in `res` before the call, and read them after it.
 * Pass the generated host-runnable constant as `hostRunnable`, because `false` traps with CL2.
 */
export function simulateCompute<L>(
  kernel: (res: L, ctx: ComputeInvocation) => void,
  res: L,
  spec: ComputePipelineSpec,
  workgroups: FixedArray<u32, 3>,
  hostRunnable: boolean,
): void {
  requireHostRunnable("simulateCompute", spec, hostRunnable);
  simulateComputeLoop(kernel, res, spec, workgroups, [0, 0, 0], false);
}

/**
 * Runs the kernel on the host over `x`, `y`, and `z` threads, rounded up by the workgroup size
 * the way `dispatchThreads` rounds them.
 * For a guarded spec it skips every invocation whose global id is outside those counts.
 * A `hostRunnable` of `false` traps with CL2.
 */
export function simulateComputeThreads<L>(
  kernel: (res: L, ctx: ComputeInvocation) => void,
  res: L,
  spec: ComputePipelineSpec,
  x: u32,
  y: u32,
  z: u32,
  hostRunnable: boolean,
): void {
  requireHostRunnable("simulateComputeThreads", spec, hostRunnable);
  const workgroups: FixedArray<u32, 3> = [
    (x + spec.workgroupSize[0] - 1) / spec.workgroupSize[0],
    (y + spec.workgroupSize[1] - 1) / spec.workgroupSize[1],
    (z + spec.workgroupSize[2] - 1) / spec.workgroupSize[2],
  ];
  simulateComputeLoop(kernel, res, spec, workgroups, [x, y, z], true);
}

/**
 * Runs a two-layout kernel on the host over every invocation of `workgroups` workgroups.
 * A `hostRunnable` of `false` traps with CL2.
 */
export function simulateCompute2<L0, L1>(
  kernel: (res0: L0, res1: L1, ctx: ComputeInvocation) => void,
  res0: L0,
  res1: L1,
  spec: ComputePipelineSpec,
  workgroups: FixedArray<u32, 3>,
  hostRunnable: boolean,
): void {
  requireHostRunnable("simulateCompute2", spec, hostRunnable);
  for (let workgroupZ: u32 = 0; workgroupZ < workgroups[2]; workgroupZ += 1) {
    for (let workgroupY: u32 = 0; workgroupY < workgroups[1]; workgroupY += 1) {
      for (let workgroupX: u32 = 0; workgroupX < workgroups[0]; workgroupX += 1) {
        for (let localZ: u32 = 0; localZ < spec.workgroupSize[2]; localZ += 1) {
          for (let localY: u32 = 0; localY < spec.workgroupSize[1]; localY += 1) {
            for (let localX: u32 = 0; localX < spec.workgroupSize[0]; localX += 1) {
              kernel(
                res0,
                res1,
                hostInvocation(
                  spec,
                  workgroups,
                  workgroupX,
                  workgroupY,
                  workgroupZ,
                  localX,
                  localY,
                  localZ,
                ),
              );
            }
          }
        }
      }
    }
  }
}

/**
 * Runs a three-layout kernel on the host over every invocation of `workgroups` workgroups.
 * A `hostRunnable` of `false` traps with CL2.
 */
export function simulateCompute3<L0, L1, L2>(
  kernel: (res0: L0, res1: L1, res2: L2, ctx: ComputeInvocation) => void,
  res0: L0,
  res1: L1,
  res2: L2,
  spec: ComputePipelineSpec,
  workgroups: FixedArray<u32, 3>,
  hostRunnable: boolean,
): void {
  requireHostRunnable("simulateCompute3", spec, hostRunnable);
  for (let workgroupZ: u32 = 0; workgroupZ < workgroups[2]; workgroupZ += 1) {
    for (let workgroupY: u32 = 0; workgroupY < workgroups[1]; workgroupY += 1) {
      for (let workgroupX: u32 = 0; workgroupX < workgroups[0]; workgroupX += 1) {
        for (let localZ: u32 = 0; localZ < spec.workgroupSize[2]; localZ += 1) {
          for (let localY: u32 = 0; localY < spec.workgroupSize[1]; localY += 1) {
            for (let localX: u32 = 0; localX < spec.workgroupSize[0]; localX += 1) {
              kernel(
                res0,
                res1,
                res2,
                hostInvocation(
                  spec,
                  workgroups,
                  workgroupX,
                  workgroupY,
                  workgroupZ,
                  localX,
                  localY,
                  localZ,
                ),
              );
            }
          }
        }
      }
    }
  }
}

/**
 * Runs a four-layout kernel on the host over every invocation of `workgroups` workgroups.
 * A `hostRunnable` of `false` traps with CL2.
 */
export function simulateCompute4<L0, L1, L2, L3>(
  kernel: (res0: L0, res1: L1, res2: L2, res3: L3, ctx: ComputeInvocation) => void,
  res0: L0,
  res1: L1,
  res2: L2,
  res3: L3,
  spec: ComputePipelineSpec,
  workgroups: FixedArray<u32, 3>,
  hostRunnable: boolean,
): void {
  requireHostRunnable("simulateCompute4", spec, hostRunnable);
  for (let workgroupZ: u32 = 0; workgroupZ < workgroups[2]; workgroupZ += 1) {
    for (let workgroupY: u32 = 0; workgroupY < workgroups[1]; workgroupY += 1) {
      for (let workgroupX: u32 = 0; workgroupX < workgroups[0]; workgroupX += 1) {
        for (let localZ: u32 = 0; localZ < spec.workgroupSize[2]; localZ += 1) {
          for (let localY: u32 = 0; localY < spec.workgroupSize[1]; localY += 1) {
            for (let localX: u32 = 0; localX < spec.workgroupSize[0]; localX += 1) {
              kernel(
                res0,
                res1,
                res2,
                res3,
                hostInvocation(
                  spec,
                  workgroups,
                  workgroupX,
                  workgroupY,
                  workgroupZ,
                  localX,
                  localY,
                  localZ,
                ),
              );
            }
          }
        }
      }
    }
  }
}

/** The format and optional blend state of one fragment output. */
@Descriptor
export class ColorTargetSpec {
  format!: GPUTextureFormat;
  blend?: GPUBlendState | null = null;
}

/**
 * The descriptor of a render pipeline declaration.
 * The generator reads `indexFormat`.
 * The generator reads `format` and the target formats only for color declarations.
 * The runtime passes `topology`, `cullMode`, `frontFace`, `blend`, and `depthStencil` to the pipeline descriptor.
 * The runtime omits the fragment state only when `depthOnly` is true and the fragment entry is empty.
 * The runtime uses a fragment state with no color targets for a depth-only pipeline with a fragment entry.
 */
@Descriptor
export class RenderPipelineSpec {
  format!: GPUTextureFormat;
  targets?: ColorTargetSpec[] = [];
  location?: u32 = 0;
  topology?: GPUPrimitiveTopology = "triangle-list";
  cullMode?: GPUCullMode = "none";
  frontFace?: GPUFrontFace = "ccw";
  indexFormat?: GPUIndexFormat = "undefined";
  blend?: GPUBlendState | null = null;
  depthStencil?: GPUDepthStencilState | null = null;
  depthOnly?: boolean = false;
}

function hostBlendComponent(
  source: f32,
  destination: f32,
  sourceAlpha: f32,
  component: GPUBlendComponent,
  channel: string,
): f32 {
  if (component.operation != "add") {
    authorTrap("RN21",
      "hostBlend",
      `${channel} srcFactor=${component.srcFactor} dstFactor=${component.dstFactor} operation=${component.operation}`,
    );
  }
  let result: f32 = 0.0;
  if (component.srcFactor == "src-alpha"
    && component.dstFactor == "one-minus-src-alpha") {
    result = source * sourceAlpha + destination * (1.0 - sourceAlpha);
  } else if (component.srcFactor == "one" && component.dstFactor == "one") {
    result = source + destination;
  } else {
    authorTrap("RN21",
      "hostBlend",
      `${channel} srcFactor=${component.srcFactor} dstFactor=${component.dstFactor} operation=${component.operation}`,
    );
  }
  return Math.min(1.0, Math.max(0.0, result as f64)) as f32;
}

/**
 * Blends one source color over one destination for a host oracle, and clamps each channel to
 * the range 0 to 1.
 * A `blend` of `null` returns `source` unchanged.
 * This function accepts the `add` operation with `src-alpha`/`one-minus-src-alpha` or `one`/`one`
 * only, and traps with RN21 otherwise.
 */
export function hostBlend(
  source: Vec4f,
  destination: Vec4f,
  blend: GPUBlendState | null,
): Vec4f {
  if (blend == null) return source;
  return new Vec4f(
    hostBlendComponent(source.x, destination.x, source.w, blend.color, "color"),
    hostBlendComponent(source.y, destination.y, source.w, blend.color, "color"),
    hostBlendComponent(source.z, destination.z, source.w, blend.color, "color"),
    hostBlendComponent(source.w, destination.w, source.w, blend.alpha, "alpha"),
  );
}

/**
 * One attribute of a vertex buffer layout.
 * `offset` is a byte offset inside the element, which a program reads from the schema's field
 * offset constant.
 * `shaderLocation` is the WGSL `@location` index.
 */
@Descriptor
export class VertexAttributeSpec {
  format!: GPUVertexFormat;
  offset!: u64;
  shaderLocation!: u32;
}

/**
 * The layout of one vertex buffer slot.
 * `arrayStride` is the element stride in bytes, which is the schema's stride constant.
 * `stepMode` is `vertex` for the vertex schema and `instance` for the instance schema.
 */
@Descriptor
export class VertexBufferLayoutSpec {
  arrayStride!: u64;
  stepMode?: GPUVertexStepMode = "vertex";
  attributes!: VertexAttributeSpec[];
}

/**
 * Declares a render pipeline with no bindings, as a module-level `const`.
 * `V` is the vertex schema, and `O` is the varyings class, which needs a `position: Vec4f` field.
 * The fragment result F is a Vec4f or a value class with one Vec4f field per target.
 * The generator reads both kernels and the literal spec.
 */
export function renderPipeline<V, O, F>(
  vertex: (value: V, ctx: VertexInvocation) => O,
  fragment: (input: O, ctx: FragmentInvocation) => F,
  spec: RenderPipelineSpec,
): RenderPipelineSpec {
  return {
    format: spec.format,
    topology: spec.topology,
    cullMode: spec.cullMode,
    frontFace: spec.frontFace,
    indexFormat: spec.indexFormat,
    blend: spec.blend,
    depthStencil: spec.depthStencil,
    depthOnly: spec.depthOnly,
    targets: spec.targets,
    location: spec.location,
  };
}

/**
 * Declares a render pipeline whose two kernels read one layout class, as a module-level `const`.
 * The bindings form group 0, and the kernels that reach a binding decide its visibility.
 * A binding no kernel reaches is a diagnostic (RN9).
 */
export function renderPipelineL<L, V, O, F>(
  vertex: (res: L, value: V, ctx: VertexInvocation) => O,
  fragment: (res: L, input: O, ctx: FragmentInvocation) => F,
  spec: RenderPipelineSpec,
): RenderPipelineSpec {
  return {
    format: spec.format,
    topology: spec.topology,
    cullMode: spec.cullMode,
    frontFace: spec.frontFace,
    indexFormat: spec.indexFormat,
    blend: spec.blend,
    depthStencil: spec.depthStencil,
    depthOnly: spec.depthOnly,
    targets: spec.targets,
    location: spec.location,
  };
}

/**
 * Declares a render pipeline with a second vertex buffer for per-instance data.
 * The instance schema `I` takes slot 1 with the step mode `instance`.
 * Its attribute locations continue after the locations of `V`.
 */
export function renderPipelineInstanced<V, I, O, F>(
  vertex: (value: V, instance: I, ctx: VertexInvocation) => O,
  fragment: (input: O, ctx: FragmentInvocation) => F,
  spec: RenderPipelineSpec,
): RenderPipelineSpec {
  return {
    format: spec.format,
    topology: spec.topology,
    cullMode: spec.cullMode,
    frontFace: spec.frontFace,
    indexFormat: spec.indexFormat,
    blend: spec.blend,
    depthStencil: spec.depthStencil,
    depthOnly: spec.depthOnly,
    targets: spec.targets,
    location: spec.location,
  };
}

function depthOnlySpec(spec: RenderPipelineSpec): RenderPipelineSpec {
  return {
    format: spec.format,
    topology: spec.topology,
    cullMode: spec.cullMode,
    frontFace: spec.frontFace,
    indexFormat: spec.indexFormat,
    blend: spec.blend,
    depthStencil: spec.depthStencil,
    depthOnly: true,
    targets: spec.targets,
    location: spec.location,
  };
}

/**
 * Declares a depth-only render pipeline with one vertex kernel, as a module-level `const`.
 */
export function renderPipelineDepth<V, O>(
  vertex: (value: V, ctx: VertexInvocation) => O,
  spec: RenderPipelineSpec,
): RenderPipelineSpec {
  return depthOnlySpec(spec);
}

/**
 * Declares a depth-only render pipeline whose vertex kernel reads one layout class in group 0.
 */
export function renderPipelineDepthL<L, V, O>(
  vertex: (res: L, value: V, ctx: VertexInvocation) => O,
  spec: RenderPipelineSpec,
): RenderPipelineSpec {
  return depthOnlySpec(spec);
}

/** Declares a depth-only pipeline with a void fragment kernel and no bindings (RN29). */
export function renderPipelineDepthFragment<V, O>(
  vertex: (value: V, ctx: VertexInvocation) => O,
  fragment: (input: O, ctx: FragmentInvocation) => void,
  spec: RenderPipelineSpec,
): RenderPipelineSpec {
  return depthOnlySpec(spec);
}

/** Declares a depth-only pipeline with a void fragment kernel and one layout class (RN29). */
export function renderPipelineDepthFragmentL<L, V, O>(
  vertex: (res: L, value: V, ctx: VertexInvocation) => O,
  fragment: (res: L, input: O, ctx: FragmentInvocation) => void,
  spec: RenderPipelineSpec,
): RenderPipelineSpec {
  return depthOnlySpec(spec);
}

/**
 * One binding of a generated bind group layout.
 * `kind` is `uniform`, `read-only-storage`, `storage`, `texture`, `storageTexture`, `sampler`,
 * `comparisonSampler`, `inputAttachment`, or `guard`.
 * `visibility` is a shader stage mask, and `minBindingSize` is the byte size the layout engine
 * computes.
 */
@Descriptor
export class BindGroupLayoutEntrySpec {
  binding!: u32;
  visibility!: u64;
  kind!: string;
  minBindingSize!: u64;
  sampleType?: GPUTextureSampleType = "float";
  format?: GPUTextureFormat;
  access?: GPUStorageTextureAccess = "write-only";
  viewDimension?: GPUTextureViewDimension = "2d";
  samplerType?: GPUSamplerBindingType = "filtering";
}

/**
 * The resource of one binding.
 * Exactly one of the three fields is not `null`, and any other count traps with TX4.
 * Build one with `bufferResource`, `textureResource`, or `samplerResource`.
 */
@Descriptor
export class BindingResource {
  buffer?: GPUBuffer | null = null;
  textureView?: GPUTextureView | null = null;
  sampler?: GPUSampler | null = null;
}

/**
 * Wraps a buffer as the resource of a `uniform`, `storage`, or `read-only-storage` binding.
 */
export function bufferResource(buffer: GPUBuffer): BindingResource {
  return { buffer, textureView: null, sampler: null };
}

/**
 * Wraps a texture view as the resource of a `texture` or `storageTexture` binding.
 */
export function textureResource(textureView: GPUTextureView): BindingResource {
  return { buffer: null, textureView, sampler: null };
}

/**
 * Wraps a sampler as the resource of a `sampler` or `comparisonSampler` binding.
 */
export function samplerResource(sampler: GPUSampler): BindingResource {
  return { buffer: null, textureView: null, sampler };
}

/**
 * One generated bind group layout, which the support module exports for each group.
 * The entries follow the layout class's field order, and a hidden `guard` entry comes last.
 */
@Descriptor
export class BindGroupLayoutSpec {
  entries!: BindGroupLayoutEntrySpec[];
}

/**
 * The compute pipeline a program dispatches.
 * It owns the WebGPU pipeline and every guard buffer, and `dispose()` releases them.
 * Each guarded dispatch records its own bounds upload before the compute pass.
 * The pipeline borrows the device and its queue for these uploads and never disposes them.
 */
export class ComputePipeline {
  private pipeline: GPUComputePipeline;
  private guardQueue: GPUQueue | null;
  private workgroup: FixedArray<u32, 3>;
  private guarded: boolean;
  private guardGroups: u32[];
  private guardBuffers: GPUBuffer[];
  private createGuardStaging: (() => GPUBuffer) | null;

  constructor(
    pipeline: GPUComputePipeline,
    workgroup: FixedArray<u32, 3>,
    guardQueue: GPUQueue | null = null,
    guarded: boolean = false,
    guardGroups: u32[] = [],
    guardBuffers: GPUBuffer[] = [],
    createGuardStaging: (() => GPUBuffer) | null = null,
  ) {
    this.pipeline = pipeline;
    this.guardQueue = guardQueue;
    this.workgroup = workgroup;
    this.guarded = guarded;
    this.guardGroups = guardGroups;
    this.guardBuffers = guardBuffers;
    this.createGuardStaging = createGuardStaging;
  }

  bindGroupLayout(group: u32): GPUBindGroupLayout {
    return this.pipeline.getBindGroupLayout(group);
  }

  guardBuffer(group: u32): GPUBuffer | null {
    let index: i32 = 0;
    while (index < this.guardGroups.length) {
      if (this.guardGroups[index] == group) {
        return this.guardBuffers[index];
      }
      index += 1;
    }
    return null;
  }

  /** Records a separate staging buffer upload to every guard buffer before the pass. */
  private recordGuard(
    encoder: GPUCommandEncoder,
    x: u32,
    y: u32,
    z: u32,
  ): void {
    if (!this.guarded) return;
    const queue: GPUQueue | null = this.guardQueue;
    if (queue == null) {
      authorTrap("PI15", "ComputePipeline.guard", "queue=missing");
      return;
    }
    const createStaging: (() => GPUBuffer) | null = this.createGuardStaging;
    if (createStaging == null) {
      authorTrap("PI15", "ComputePipeline.guard", "staging=missing");
      return;
    }
    using staging = createStaging();
    const bytes: u8[] = Context.bytesOf<FixedArray<u32, 4>>([x, y, z, 0]);
    queue.writeBuffer(staging, 0, bytes);
    let index: i32 = 0;
    while (index < this.guardBuffers.length) {
      encoder.copyBufferToBuffer(staging, 0, this.guardBuffers[index], 0, 16);
      index += 1;
    }
  }

  private recordDispatch(
    encoder: GPUCommandEncoder,
    groups: GPUBindGroup[],
    x: u32,
    y: u32,
    z: u32,
  ): void {
    using pass = encoder.beginComputePassDefault();
    pass.setPipeline(this.pipeline);
    let group: i32 = 0;
    while (group < groups.length) {
      pass.setBindGroup(group as u32, groups[group]);
      group += 1;
    }
    pass.dispatchWorkgroups(x, y, z);
    pass.end();
  }

  dispatch(
    encoder: GPUCommandEncoder,
    groups: GPUBindGroup[],
    x: u32,
    y: u32,
    z: u32,
  ): void {
    this.recordGuard(
      encoder,
      x * this.workgroup[0],
      y * this.workgroup[1],
      z * this.workgroup[2],
    );
    this.recordDispatch(encoder, groups, x, y, z);
  }

  dispatchThreads(
    encoder: GPUCommandEncoder,
    groups: GPUBindGroup[],
    x: u32,
    y: u32,
    z: u32,
  ): void {
    this.recordGuard(encoder, x, y, z);
    this.recordDispatch(
      encoder,
      groups,
      (x + this.workgroup[0] - 1) / this.workgroup[0],
      (y + this.workgroup[1] - 1) / this.workgroup[1],
      (z + this.workgroup[2] - 1) / this.workgroup[2],
    );
  }

  dispatchIndirect(
    encoder: GPUCommandEncoder,
    groups: GPUBindGroup[],
    buffer: GPUBuffer,
    offset: u64,
  ): void {
    if (this.guarded) {
      authorTrap("PI16", "ComputePipeline.dispatchIndirect", "guarded=true");
      return;
    }
    using pass = encoder.beginComputePassDefault();
    pass.setPipeline(this.pipeline);
    let group: i32 = 0;
    while (group < groups.length) {
      pass.setBindGroup(group as u32, groups[group]);
      group += 1;
    }
    pass.dispatchWorkgroupsIndirect(buffer, offset);
    pass.end();
  }

  dispatchTimed(
    encoder: GPUCommandEncoder,
    groups: GPUBindGroup[],
    x: u32,
    y: u32,
    z: u32,
    pair: TimestampPair,
  ): void {
    this.recordGuard(
      encoder,
      x * this.workgroup[0],
      y * this.workgroup[1],
      z * this.workgroup[2],
    );
    using pass = encoder.beginComputePass({
      timestampWrites: {
        querySet: pair.querySet(),
        beginningOfPassWriteIndex: 0,
        endOfPassWriteIndex: 1,
      },
    });
    pass.setPipeline(this.pipeline);
    let group: i32 = 0;
    while (group < groups.length) {
      pass.setBindGroup(group as u32, groups[group]);
      group += 1;
    }
    pass.dispatchWorkgroups(x, y, z);
    pass.end();
  }

  dispose(): void {
    let index: i32 = 0;
    while (index < this.guardBuffers.length) {
      this.guardBuffers[index].dispose();
      index += 1;
    }
    this.guardQueue = null;
    this.createGuardStaging = null;
    this.pipeline.dispose();
  }

  [Symbol.dispose](): void {
    this.dispose();
  }
}

/**
 * A pair of timestamp queries and the 16-byte buffer they resolve into.
 * `resolve` records the resolve, and `copyTo` moves the 16 bytes into a readback buffer.
 * `dispose()` destroys the query set and releases the resolve buffer.
 */
export class TimestampPair {
  constructor(private queries: GPUQuerySet, private resolved: GPUBuffer) {}

  querySet(): GPUQuerySet {
    return this.queries;
  }

  resolve(encoder: GPUCommandEncoder): void {
    encoder.resolveQuerySet(this.queries, 0, 2, this.resolved, 0);
  }

  copyTo(
    encoder: GPUCommandEncoder,
    readback: Buffer<FixedArray<u64, 2>>,
  ): void {
    encoder.copyBufferToBuffer(this.resolved, 0, readback.handle(), 0, 16);
  }

  dispose(): void {
    this.queries.destroy();
    this.queries.dispose();
    this.resolved.dispose();
  }

  [Symbol.dispose](): void {
    this.dispose();
  }
}

/**
 * Creates a `TimestampPair` on the device, which the caller disposes.
 * When the device lacks the `timestamp-query` feature, this function returns `null`, so a
 * program can continue without timestamps.
 */
export function createTimestampPair(device: GPUDevice): TimestampPair | null {
  if (!device.hasFeature("timestamp-query")) {
    return null;
  }
  const queries: GPUQuerySet = device.createQuerySet({
    label: "typegpu-timestamps",
    type: "timestamp",
    count: 2,
  });
  const resolved: GPUBuffer = device.createBuffer({
    label: "typegpu-timestamp-resolve",
    size: 16,
    usage: GPUBufferUsage.QUERY_RESOLVE + GPUBufferUsage.COPY_SRC,
  });
  return new TimestampPair(queries, resolved);
}

/**
 * The render pipeline a program binds into a render pass.
 * `bind` sets the pipeline, the bind groups, and each vertex buffer at its full size.
 * When the declaration names no `indexFormat`, `setIndexBuffer` traps with RN18.
 */
export class RenderPipeline {
  constructor(private pipeline: GPURenderPipeline, private indexFormat: GPUIndexFormat) {}

  bindGroupLayout(group: u32): GPUBindGroupLayout {
    return this.pipeline.getBindGroupLayout(group);
  }

  bind(
    pass: GPURenderPassEncoder,
    groups: GPUBindGroup[],
    vertexBuffers: GPUBuffer[],
  ): void {
    pass.setPipeline(this.pipeline);
    let group: i32 = 0;
    while (group < groups.length) {
      pass.setBindGroup(group as u32, groups[group]);
      group += 1;
    }
    let slot: i32 = 0;
    while (slot < vertexBuffers.length) {
      pass.setVertexBuffer(slot as u32, vertexBuffers[slot], 0, vertexBuffers[slot].size);
      slot += 1;
    }
  }

  setIndexBuffer(pass: GPURenderPassEncoder, buffer: GPUBuffer): void {
    if (this.indexFormat == "undefined") {
      authorTrap("RN18", "RenderPipeline.setIndexBuffer", "indexFormat=undefined");
      return;
    }
    pass.setIndexBuffer(buffer, this.indexFormat, 0, buffer.size);
  }

  bindSubpass(
    pass: GPUSubpassRenderPassEncoder,
    groups: GPUBindGroup[],
    vertexBuffers: GPUBuffer[],
  ): void {
    pass.setPipeline(this.pipeline);
    let group: i32 = 0;
    while (group < groups.length) {
      pass.setBindGroup(group as u32, groups[group]);
      group += 1;
    }
    let slot: i32 = 0;
    while (slot < vertexBuffers.length) {
      pass.setVertexBuffer(slot as u32, vertexBuffers[slot], 0, vertexBuffers[slot].size);
      slot += 1;
    }
  }

  setIndexBufferSubpass(pass: GPUSubpassRenderPassEncoder, buffer: GPUBuffer): void {
    if (this.indexFormat == "undefined") {
      authorTrap("RN18", "RenderPipeline.setIndexBufferSubpass", "indexFormat=undefined");
      return;
    }
    pass.setIndexBuffer(buffer, this.indexFormat, 0, buffer.size);
  }

  dispose(): void {
    this.pipeline.dispose();
  }

  [Symbol.dispose](): void {
    this.dispose();
  }
}

function nativeBindGroupLayoutEntries(
  layouts: BindGroupLayoutSpec[],
): GPUBindGroupLayoutEntry[][] {
  const groups: GPUBindGroupLayoutEntry[][] = [];
  let group: i32 = 0;
  while (group < layouts.length) {
    const entries: GPUBindGroupLayoutEntry[] = [];
    let binding: i32 = 0;
    while (binding < layouts[group].entries.length) {
      const source: BindGroupLayoutEntrySpec = layouts[group].entries[binding];
      if (source.kind == "uniform" || source.kind == "guard") {
        entries.push({
          binding: source.binding,
          visibility: source.visibility,
          buffer: { type: "uniform", minBindingSize: source.minBindingSize },
        });
      } else if (source.kind == "read-only-storage") {
        entries.push({
          binding: source.binding,
          visibility: source.visibility,
          buffer: { type: "read-only-storage", minBindingSize: source.minBindingSize },
        });
      } else if (source.kind == "storage") {
        entries.push({
          binding: source.binding,
          visibility: source.visibility,
          buffer: { type: "storage", minBindingSize: source.minBindingSize },
        });
      } else if (source.kind == "inputAttachment") {
        entries.push({
          binding: source.binding,
          visibility: source.visibility,
          inputAttachment: { sampleType: "float", multisampled: false },
        });
      } else if (source.kind == "texture") {
        entries.push({
          binding: source.binding,
          visibility: source.visibility,
          texture: {
            sampleType: source.sampleType,
            viewDimension: source.viewDimension,
            multisampled: false,
          },
        });
      } else if (source.kind == "storageTexture") {
        if (source.format != undefined) {
          entries.push({
            binding: source.binding,
            visibility: source.visibility,
            storageTexture: {
              access: source.access,
              format: source.format,
              viewDimension: source.viewDimension,
            },
          });
        } else {
          authorTrap("TX5", "storageTexture", `binding=${source.binding} has no format`);
        }
      } else if (source.kind == "sampler" || source.kind == "comparisonSampler") {
        entries.push({
          binding: source.binding,
          visibility: source.visibility,
          sampler: { type: source.samplerType },
        });
      } else {
        authorTrap("TX5", "bind group layout", `binding=${source.binding} has unknown kind=${source.kind}`);
      }
      binding += 1;
    }
    groups.push(entries);
    group += 1;
  }
  return groups;
}

function createNativeBindGroupLayouts(
  device: GPUDevice,
  entries: GPUBindGroupLayoutEntry[][],
): GPUBindGroupLayout[] {
  const nativeLayouts: GPUBindGroupLayout[] = [];
  let group: i32 = 0;
  while (group < entries.length) {
    nativeLayouts.push(device.createBindGroupLayout({ entries: entries[group] }));
    group += 1;
  }
  return nativeLayouts;
}

function computePipelineDescriptor(
  shader: GPUShaderModule,
  layout: GPUPipelineLayout,
  entry: string,
): GPUComputePipelineDescriptor {
  return {
    layout,
    compute: { module: shader, entryPoint: entry },
  };
}

function nativeVertexBufferLayouts(
  vertexLayouts: VertexBufferLayoutSpec[],
): GPUVertexBufferLayout[] {
  const nativeVertexLayouts: GPUVertexBufferLayout[] = [];
  let slot: i32 = 0;
  while (slot < vertexLayouts.length) {
    const attributes: GPUVertexAttribute[] = [];
    let attribute: i32 = 0;
    while (attribute < vertexLayouts[slot].attributes.length) {
      const source: VertexAttributeSpec = vertexLayouts[slot].attributes[attribute];
      attributes.push({
        format: source.format,
        offset: source.offset,
        shaderLocation: source.shaderLocation,
      });
      attribute += 1;
    }
    nativeVertexLayouts.push({
      arrayStride: vertexLayouts[slot].arrayStride,
      stepMode: vertexLayouts[slot].stepMode,
      attributes,
    });
    slot += 1;
  }
  return nativeVertexLayouts;
}

function renderPipelineDescriptor(
  shader: GPUShaderModule,
  layout: GPUPipelineLayout,
  vertexEntry: string,
  fragmentEntry: string,
  vertexLayouts: GPUVertexBufferLayout[],
  spec: RenderPipelineSpec,
): GPURenderPipelineDescriptor {
  let fragment: GPUFragmentState | null = null;
  if (!spec.depthOnly || fragmentEntry != "") {
    const targets: GPUColorTargetState[] = [];
    if (!spec.depthOnly) {
      for (const target of spec.targets) {
        targets.push({ format: target.format, blend: target.blend });
      }
      if (targets.length == 0) {
        targets.push({ format: spec.format, blend: spec.blend });
      }
    }
    fragment = { module: shader, entryPoint: fragmentEntry, targets };
  }
  return {
    layout,
    vertex: { module: shader, entryPoint: vertexEntry, buffers: vertexLayouts },
    primitive: {
      topology: spec.topology,
      cullMode: spec.cullMode,
      frontFace: spec.frontFace,
    },
    depthStencil: spec.depthStencil,
    fragment,
  };
}

function finishComputePipeline(
  pipeline: GPUComputePipeline,
  workgroup: FixedArray<u32, 3>,
  guardGroups: u32[],
  guardBuffers: GPUBuffer[],
  guardQueue: GPUQueue | null,
  createGuardStaging: () => GPUBuffer,
): ComputePipeline {
  return new ComputePipeline(
    pipeline,
    workgroup,
    guardQueue,
    guardBuffers.length > 0,
    guardGroups,
    guardBuffers,
    createGuardStaging,
  );
}

function finishRenderPipeline(
  pipeline: GPURenderPipeline,
  spec: RenderPipelineSpec,
): RenderPipeline {
  return new RenderPipeline(pipeline, spec.indexFormat);
}

/**
 * Creates a `ComputePipeline` from the generated WGSL, entry name, layouts, and workgroup size.
 * The call runs inside the caller's validation error scope and does not await.
 * It creates one guard buffer per `guard` layout entry, and the pipeline disposes them.
 * A stored function captures the device to create a staging buffer for each guarded dispatch.
 * The caller keeps the device and its queue alive until the pipeline is disposed.
 */
export function createComputePipeline(
  device: GPUDevice,
  wgsl: string,
  entry: string,
  layouts: BindGroupLayoutSpec[],
  workgroup: FixedArray<u32, 3>,
): ComputePipeline {
  const guardGroups: u32[] = [];
  const guardBuffers: GPUBuffer[] = [];
  let guardGroup: i32 = 0;
  while (guardGroup < layouts.length) {
    let guardEntry: i32 = 0;
    while (guardEntry < layouts[guardGroup].entries.length) {
      if (layouts[guardGroup].entries[guardEntry].kind == "guard") {
        guardGroups.push(guardGroup as u32);
        guardBuffers.push(device.createBuffer({
          label: "typegpu-dispatch-guard",
          size: 16,
          usage: GPUBufferUsage.UNIFORM + GPUBufferUsage.COPY_DST,
        }));
      }
      guardEntry += 1;
    }
    guardGroup += 1;
  }
  const layoutEntries: GPUBindGroupLayoutEntry[][] = nativeBindGroupLayoutEntries(layouts);
  const nativeLayouts: GPUBindGroupLayout[] = createNativeBindGroupLayouts(device, layoutEntries);
  using shader = device.createShaderModule({ code: wgsl });
  using layout = device.createPipelineLayout({ bindGroupLayouts: nativeLayouts });
  const pipeline = device.createComputePipeline(computePipelineDescriptor(shader, layout, entry));
  let group: i32 = 0;
  while (group < nativeLayouts.length) {
    nativeLayouts[group].dispose();
    group += 1;
  }
  const guardQueue: GPUQueue | null = guardBuffers.length > 0 ? device.queue : null;
  const guardDevice = device;
  const createGuardStaging = (): GPUBuffer => {
    return guardDevice.createBuffer({
      label: "typegpu-dispatch-guard-staging",
      size: 16,
      usage: GPUBufferUsage.COPY_SRC + GPUBufferUsage.COPY_DST,
    });
  };
  return finishComputePipeline(
    pipeline,
    workgroup,
    guardGroups,
    guardBuffers,
    guardQueue,
    createGuardStaging,
  );
}

/**
 * Creates a `RenderPipeline` from the generated WGSL, entry names, layouts, and vertex layouts.
 * A depth-only spec requires a depth stencil state (RN27).
 * A depth-only pipeline with a fragment entry uses an empty color target list (RN29).
 * If `spec.location` is nonzero, the call traps with RN24.
 * The call runs inside the caller's validation error scope and does not await.
 * The caller disposes the result.
 */
export function createRenderPipeline(
  device: GPUDevice,
  wgsl: string,
  vertexEntry: string,
  fragmentEntry: string,
  layouts: BindGroupLayoutSpec[],
  vertexLayouts: VertexBufferLayoutSpec[],
  spec: RenderPipelineSpec,
): RenderPipeline {
  if (spec.depthOnly && spec.depthStencil == null) {
    authorTrap("RN27", "createRenderPipeline", "depth-only pipeline requires a depthStencil state");
  }
  if (spec.location != 0) {
    authorTrap("RN24", "createRenderPipeline", `location=${spec.location}`);
  }
  return buildRenderPipeline(device, null, 0, wgsl, vertexEntry, fragmentEntry, layouts, vertexLayouts, spec);
}

/**
 * Creates the pipeline for one subpass.
 * A depth-only spec traps with RN27.
 * The call runs inside the caller's validation error scope and does not await.
 */
export function createSubpassRenderPipeline(
  device: GPUDevice,
  passLayout: GPUSubpassPassLayout,
  subpassIndex: u32,
  wgsl: string,
  vertexEntry: string,
  fragmentEntry: string,
  layouts: BindGroupLayoutSpec[],
  vertexLayouts: VertexBufferLayoutSpec[],
  spec: RenderPipelineSpec,
): RenderPipeline {
  if (spec.depthOnly) {
    authorTrap("RN27", "createSubpassRenderPipeline", "depth-only pipeline is unavailable for subpasses");
  }
  return buildRenderPipeline(device, passLayout, subpassIndex, wgsl, vertexEntry, fragmentEntry, layouts, vertexLayouts, spec);
}

function buildRenderPipeline(
  device: GPUDevice,
  passLayout: GPUSubpassPassLayout | null,
  subpassIndex: u32,
  wgsl: string,
  vertexEntry: string,
  fragmentEntry: string,
  layouts: BindGroupLayoutSpec[],
  vertexLayouts: VertexBufferLayoutSpec[],
  spec: RenderPipelineSpec,
): RenderPipeline {
  const layoutEntries: GPUBindGroupLayoutEntry[][] = nativeBindGroupLayoutEntries(layouts);
  const nativeLayouts: GPUBindGroupLayout[] = createNativeBindGroupLayouts(device, layoutEntries);
  const nativeVertexLayouts: GPUVertexBufferLayout[] = nativeVertexBufferLayouts(vertexLayouts);
  using shader = device.createShaderModule({ code: wgsl });
  using layout = device.createPipelineLayout({ bindGroupLayouts: nativeLayouts });
  const descriptor = renderPipelineDescriptor(
    shader,
    layout,
    vertexEntry,
    fragmentEntry,
    nativeVertexLayouts,
    spec,
  );
  const pipeline = passLayout == null
    ? device.createRenderPipeline(descriptor)
    : device.createSubpassRenderPipeline(descriptor, passLayout, subpassIndex);
  let group: i32 = 0;
  while (group < nativeLayouts.length) {
    nativeLayouts[group].dispose();
    group += 1;
  }
  return finishRenderPipeline(pipeline, spec);
}

/**
 * The shader stage masks a generated bind group layout entry carries in `visibility`.
 * A binding that two stages reach carries the sum of the two masks.
 */
export const COMPUTE_VISIBILITY: u64 = GPUShaderStage.COMPUTE;
export const VERTEX_VISIBILITY: u64 = GPUShaderStage.VERTEX;
export const FRAGMENT_VISIBILITY: u64 = GPUShaderStage.FRAGMENT;

function bindGroupEntries(
  spec: BindGroupLayoutSpec,
  resources: BindingResource[],
  guardBuffer: GPUBuffer | null = null,
): GPUBindGroupEntry[] {
  let authorCount: i32 = 0;
  let countIndex: i32 = 0;
  while (countIndex < spec.entries.length) {
    const kind = spec.entries[countIndex].kind;
    if (kind != "guard" && kind != "inputAttachment") authorCount += 1;
    countIndex += 1;
  }
  if (authorCount != resources.length) {
    authorTrap("PI9", "createBindGroup", `expected ${authorCount} resources but received ${resources.length}`);
  }
  const entries: GPUBindGroupEntry[] = [];
  let index: i32 = 0;
  let resourceIndex: i32 = 0;
  while (index < spec.entries.length) {
    const specEntry: BindGroupLayoutEntrySpec = spec.entries[index];
    if (specEntry.kind == "inputAttachment") {
      index += 1;
      continue;
    }
    let resource: BindingResource = { buffer: null, textureView: null, sampler: null };
    if (specEntry.kind == "guard") {
      if (guardBuffer == null) {
        authorTrap("PI15", "createBindGroup", `binding=${specEntry.binding} has no guard buffer`);
      } else {
        resource = bufferResource(guardBuffer);
      }
    } else {
      resource = resources[resourceIndex];
      resourceIndex += 1;
    }
    let actual: string = "none";
    let fieldCount: u32 = 0;
    if (resource.buffer != null) {
      actual = "buffer";
      fieldCount += 1;
    }
    if (resource.textureView != null) {
      actual = "texture";
      fieldCount += 1;
    }
    if (resource.sampler != null) {
      actual = "sampler";
      fieldCount += 1;
    }
    if (fieldCount != 1) {
      authorTrap("TX4", "createBindGroup", `binding=${specEntry.binding} resourceFields=${fieldCount}`);
    }
    let expected: string = "unknown";
    if (specEntry.kind == "uniform" || specEntry.kind == "read-only-storage"
      || specEntry.kind == "guard"
      || specEntry.kind == "storage") expected = "buffer";
    if (specEntry.kind == "texture" || specEntry.kind == "storageTexture") expected = "texture";
    if (specEntry.kind == "sampler" || specEntry.kind == "comparisonSampler") expected = "sampler";
    if (expected == "unknown") {
      authorTrap("TX5", "createBindGroup", `binding=${specEntry.binding} has unknown kind=${specEntry.kind}`);
    }
    if (actual != expected) {
      authorTrap("TX4", "createBindGroup", `binding=${specEntry.binding} expected=${expected} actual=${actual}`);
    }
    entries.push({
      binding: specEntry.binding,
      buffer: resource.buffer,
      textureView: resource.textureView,
      sampler: resource.sampler,
    });
    index += 1;
  }
  return entries;
}

/**
 * Creates a bind group with the buffer, texture, and sampler resources in declaration order.
 * An incorrect resource count traps with PI9.
 * A `guard` entry takes `guardBuffer`. An `inputAttachment` entry takes no resource and adds no native entry.
 */
export function createBindGroup(
  device: GPUDevice,
  layout: GPUBindGroupLayout,
  spec: BindGroupLayoutSpec,
  resources: BindingResource[],
  guardBuffer: GPUBuffer | null = null,
): GPUBindGroup {
  return device.createBindGroup({
    layout,
    entries: bindGroupEntries(spec, resources, guardBuffer),
  });
}
