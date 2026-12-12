// The data module cannot see the page, so it asks here for the address shared links start with, and whether the
// browser can draw the 3D scenes: WebGPU with an adapter.
export const later = async () => ({
  origin: location.origin,
  gpu: Boolean(await navigator.gpu?.requestAdapter().catch(() => null)),
});
