import type { IconName as Name } from "./IconTypes";

export type IconName = Name;

const paths: Record<IconName, string> = {
  overview: "M4 4h6v6H4zM14 4h6v6h-6zM4 14h6v6H4zM14 14h6v6h-6z",
  folder: "M3 7.5V19h18V7.5h-8l-2-3H3v3Z M3 9h18",
  image: "M4 4h16v16H4zM4 16l5-5 4 4 3-3 4 4M16 8h.01",
  media: "M4 5h16v14H4zM10 9l5 3-5 3V9Z",
  duplicate: "M8 8h12v12H8zM4 16V4h12M12 12h4M14 10v4",
  task: "M4 6h10M4 12h10M4 18h7M18 15v6M15 18h6",
  history: "M4 4v5h5M4.8 15a8 8 0 1 0 .5-7M12 7v5l3 2",
  settings: "M12 9a3 3 0 1 0 0 6 3 3 0 0 0 0-6ZM19 13.5v-3l-2-.7-.6-1.4.9-1.9-2.1-2.1-1.9.9-1.4-.6-.7-2h-3l-.7 2-1.4.6-1.9-.9-2.1 2.1.9 1.9-.6 1.4-2 .7v3l2 .7.6 1.4-.9 1.9 2.1 2.1 1.9-.9 1.4.6.7 2h3l.7-2 1.4-.6 1.9.9 2.1-2.1-.9-1.9.6-1.4 2-.7Z",
  shield: "M12 3l8 3v6c0 4.5-3.2 7.5-8 9-4.8-1.5-8-4.5-8-9V6l8-3ZM8 12l2.5 2.5L16 9",
  arrow: "M5 12h14M14 7l5 5-5 5",
  plane: "M3 10.5L21 3l-7.5 18-2.3-7.2L3 10.5ZM11.2 13.8L21 3",
};

export function Icon({ name, size = 20 }: { name: IconName; size?: number }) {
  return (
    <svg width={size} height={size} viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.7" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
      <path d={paths[name]} />
    </svg>
  );
}

