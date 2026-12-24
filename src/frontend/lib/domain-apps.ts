const DOMAIN_APP_MAP: [string, string, string][] = [
  // [domain pattern, app name, category]
  ["youtube", "YouTube", "video"],
  ["googlevideo", "YouTube", "video"],
  ["ytimg", "YouTube", "video"],
  ["netflix", "Netflix", "video"],
  ["nflxvideo", "Netflix", "video"],
  ["facebook", "Facebook", "social"],
  ["fbcdn", "Facebook", "social"],
  ["instagram", "Instagram", "social"],
  ["cdninstagram", "Instagram", "social"],
  ["tiktok", "TikTok", "social"],
  ["tiktokcdn", "TikTok", "social"],
  ["twitter", "X (Twitter)", "social"],
  ["twimg", "X (Twitter)", "social"],
  ["x.com", "X (Twitter)", "social"],
  ["whatsapp", "WhatsApp", "messaging"],
  ["telegram", "Telegram", "messaging"],
  ["discord", "Discord", "messaging"],
  ["discordapp", "Discord", "messaging"],
  ["zalo", "Zalo", "messaging"],
  ["zoom", "Zoom", "meeting"],
  ["teams.microsoft", "MS Teams", "meeting"],
  ["skype", "Skype", "meeting"],
  ["spotify", "Spotify", "music"],
  ["scdn", "Spotify", "music"],
  ["apple.com", "Apple", "tech"],
  ["icloud", "iCloud", "cloud"],
  ["google", "Google", "search"],
  ["googleapis", "Google", "cloud"],
  ["gstatic", "Google", "cdn"],
  ["microsoft", "Microsoft", "tech"],
  ["windows", "Windows", "os"],
  ["office", "Office 365", "productivity"],
  ["outlook", "Outlook", "email"],
  ["live.com", "Microsoft", "tech"],
  ["amazon", "Amazon", "shopping"],
  ["amazonaws", "AWS", "cloud"],
  ["cloudfront", "CloudFront", "cdn"],
  ["cloudflare", "Cloudflare", "cdn"],
  ["akamai", "Akamai", "cdn"],
  ["steam", "Steam", "gaming"],
  ["steampowered", "Steam", "gaming"],
  ["twitch", "Twitch", "streaming"],
  ["github", "GitHub", "dev"],
  ["stackoverflow", "StackOverflow", "dev"],
  ["shopee", "Shopee", "shopping"],
  ["lazada", "Lazada", "shopping"],
  ["tiki.vn", "Tiki", "shopping"],
  ["grab", "Grab", "transport"],
];

export interface AppInfo {
  name: string;
  category: string;
}

export function domainToApp(domain: string): AppInfo | null {
  const d = domain.toLowerCase();
  for (const [pattern, name, category] of DOMAIN_APP_MAP) {
    if (d.includes(pattern)) return { name, category };
  }
  return null;
}

const CATEGORY_COLORS: Record<string, string> = {
  video: "bg-red-500/20 text-red-400",
  social: "bg-blue-500/20 text-blue-400",
  messaging: "bg-green-500/20 text-green-400",
  meeting: "bg-purple-500/20 text-purple-400",
  music: "bg-emerald-500/20 text-emerald-400",
  gaming: "bg-orange-500/20 text-orange-400",
  streaming: "bg-violet-500/20 text-violet-400",
  shopping: "bg-yellow-500/20 text-yellow-400",
  dev: "bg-gray-500/20 text-gray-400",
  cloud: "bg-cyan-500/20 text-cyan-400",
  cdn: "bg-slate-500/20 text-slate-400",
  tech: "bg-indigo-500/20 text-indigo-400",
  search: "bg-sky-500/20 text-sky-400",
  email: "bg-teal-500/20 text-teal-400",
  productivity: "bg-amber-500/20 text-amber-400",
  os: "bg-zinc-500/20 text-zinc-400",
  transport: "bg-lime-500/20 text-lime-400",
};

export function categoryColor(category: string): string {
  return CATEGORY_COLORS[category] ?? "bg-muted text-muted-foreground";
}
