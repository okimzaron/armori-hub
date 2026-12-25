/** The light effects of the R75, in the order the keyboard counts them, and its colors. */
type Effect = { name: string; color: boolean; speed: boolean };

/** These make their own colors. */
const OWN_COLORS = new Set([0, 24, 28, 29, 32, 45]);
/** These don't move. */
const STILL = new Set([0, 1, 2, 3, 4, 45]);

export const EFFECTS: Effect[] = [
  "Off", "One color", "Two colors: letters and the rest", "Fade, top to bottom", "Fade, left to right", "Breathing",
  "Pale band", "Dark band", "Pale pinwheel", "Dark pinwheel", "Pale spiral", "Dark spiral",
  "All colors, everywhere at once", "Rainbow, left to right", "Rainbow, top to bottom", "Rainbow arrows",
  "Rainbow, from the middle", "Rainbow, from two middles", "Rainbow pinwheel", "Rainbow spiral",
  "Beacon", "Rainbow beacon", "Rainbow pinwheels", "Raindrops", "Jellybean raindrops",
  "Breathing colors", "Swinging colors", "Color wave", "Pixel rain", "Pixel flow", "Pixel fractal",
  "Typing heatmap", "Digital rain", "Keys light up", "Keys change color",
  "Your row: soft", "Your row: from every key", "Cross", "Cross: from every key", "Nexus", "Nexus: from every key",
  "Splash", "Splash: from every key", "One color splash", "One color splash: from every key", "Everything off",
].map((name, number) => ({ name, color: !OWN_COLORS.has(number), speed: !STILL.has(number) }));

/** The keyboard has its own circle of colors: 0 to 255 in place of 0 to 360 degrees. The brightness is separate. */
export function toHex(hue: number, saturation: number): string {
  const part = (offset: number) => {
    const k = (offset + (hue / 256) * 6) % 6;
    const light = 1 - (saturation / 255) * Math.max(0, Math.min(k, 4 - k, 1));
    return Math.round(light * 255).toString(16).padStart(2, "0");
  };
  return `#${part(5)}${part(3)}${part(1)}`;
}

export function fromHex(hex: string): { hue: number; saturation: number } {
  const [red, green, blue] = [1, 3, 5].map((at) => parseInt(hex.slice(at, at + 2), 16));
  const most = Math.max(red, green, blue);
  const spread = most - Math.min(red, green, blue);
  if (spread === 0) return { hue: 0, saturation: 0 };
  const sixth = most === red ? (green - blue) / spread : most === green ? 2 + (blue - red) / spread : 4 + (red - green) / spread;
  return { hue: Math.round(((sixth + 6) % 6) * (256 / 6)) % 256, saturation: Math.round((spread / most) * 255) };
}
