/** Takes the links out of pasted text. The same link counts once. */
export function findLinks(text: string): string[] {
  const words = text.split(/\s+/).filter(Boolean);
  const links = words.map((word) => (/^(www\.|(m\.)?(youtube|twitch|tiktok|instagram)\.|youtu\.be\/|x\.com\/|twitter\.com\/|kick\.com\/)/i.test(word) ? `https://${word}` : word));
  return [...new Set(links.filter((word) => /^https?:\/\/[^/]+\.[^/]+/i.test(word)))];
}
