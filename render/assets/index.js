// Keep this runtime query in lockstep with app.js. It invalidates the unbundled ES-module graph
// when loader/registry semantics change; authored payloads have their own SHA-256 cache keys.
export { AssetPipelineError } from "./errors.js?v=10678";
export {
  boundingSphereDiameterFromSize,
  estimateProjectedPixelHeight,
  LodSelectionState,
  lodMinimumPixelHeight,
  maximumAxisScale,
  selectLodByProjectedPixelHeight,
  selectLodWithHysteresis,
} from "./lod.js?v=10678";
export {
  cloneStaticGltfScene,
  createGltfLoaderAdapter,
  disposeGltfSource,
  disposeResourceSet,
  disposeSceneResources,
  selectGltfScene,
} from "./resource_utils.js?v=10678";
export {
  AssetInstance,
  AssetRegistry,
  normalizeAssetManifest,
  normalizeVisualProfile,
} from "./asset_registry.js?v=10678";
