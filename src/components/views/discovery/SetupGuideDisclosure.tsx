import { useState } from "react";
import { ChevronDown, ChevronRight } from "lucide-react";
import { HairlinePanel } from "../../ui/HairlinePanel.tsx";

interface SetupGuideDisclosureProps {
  defaultExpanded: boolean;
}

const STEPS = [
  {
    step: "1",
    title: "Unlock Developer options",
    body: "On your TV, open Settings → System → About, then press OK on Android TV OS build 7 times.",
  },
  {
    step: "2",
    title: "Enable Wireless debugging",
    body: "Go back to Developer options and turn on Wireless debugging (Android 11+) or Network debugging (older TVs).",
  },
  {
    step: "3",
    title: "Pair or allow this computer",
    body: "Enter the 6-digit pairing code for Wireless debugging, or press Allow on your TV when connecting over port 5555.",
  },
];

export function SetupGuideDisclosure({
  defaultExpanded,
}: SetupGuideDisclosureProps) {
  const [expanded, setExpanded] = useState(defaultExpanded);

  return (
    <HairlinePanel>
      <button
        type="button"
        onClick={() => setExpanded((v) => !v)}
        aria-expanded={expanded}
        className="w-full px-4 py-3 flex items-center justify-between gap-3 text-left hover:bg-hover cursor-pointer transition-colors duration-140"
      >
        <div className="flex items-center gap-2 min-w-0">
          {expanded ? (
            <ChevronDown
              className="w-4 h-4 text-fg-tertiary shrink-0"
              strokeWidth={1.8}
            />
          ) : (
            <ChevronRight
              className="w-4 h-4 text-fg-tertiary shrink-0"
              strokeWidth={1.8}
            />
          )}
          <span className="text-[13px] font-medium text-fg-primary truncate">
            First time connecting a TV? Enable Developer Mode
          </span>
        </div>
        <span className="text-[11px] text-fg-tertiary whitespace-nowrap">
          {expanded ? "Hide guide" : "3 quick steps"}
        </span>
      </button>

      {expanded && (
        <div className="divide-y divide-border-subtle">
          {STEPS.map((item) => (
            <div
              key={item.step}
              className="px-4 py-2.5 flex items-start gap-3 bg-surface"
            >
              <span className="w-5 h-5 mt-0.5 rounded-full bg-surface-muted border border-border-default inline-flex items-center justify-center text-[11px] font-semibold text-fg-secondary tabular shrink-0">
                {item.step}
              </span>
              <div className="min-w-0">
                <div className="text-[13px] font-medium text-fg-primary">
                  {item.title}
                </div>
                <p className="text-[12px] leading-snug text-fg-secondary mt-0.5">
                  {item.body}
                </p>
              </div>
            </div>
          ))}
        </div>
      )}
    </HairlinePanel>
  );
}
