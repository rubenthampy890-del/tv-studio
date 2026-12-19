export function Skeleton({ className = "h-4 w-24" }: { className?: string }) {
  return <div className={`skeleton-bar ${className}`} aria-hidden="true" />;
}
