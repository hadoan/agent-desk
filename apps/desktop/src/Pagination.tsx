import { useLayoutEffect, useRef, useState, type ReactNode } from "react";
import { ArrowUp, ChevronLeft, ChevronRight } from "lucide-react";
import { useText } from "./i18n";

export const pageSize = 50;

// Keep the expensive React row factories behind the page boundary, including
// when one page crosses two sections of the inbox or workspace search.
export type RowSource = {
  total: number;
  render: (start: number, end: number) => ReactNode[];
};
export function rows<T>(
  items: readonly T[],
  render: (item: T) => ReactNode,
): RowSource {
  return {
    total: items.length,
    render: (start, end) => items.slice(start, end).map(render),
  };
}
export function combine(sources: RowSource[]): RowSource {
  let total = 0;
  const sections = sources.map((source) => {
    const offset = total;
    total += source.total;
    return { source, offset };
  });
  return {
    total,
    render: (start, end) =>
      sections.flatMap(({ source, offset }) => {
        const first = Math.max(0, start - offset);
        const last = Math.min(source.total, end - offset);
        return first < last ? source.render(first, last) : [];
      }),
  };
}

// The caller keys this component by the workspace, view and active filters.
// The range is zero-based with an exclusive end, like Array.slice.
export function Pagination({
  total,
  label,
  children,
  onOffsetChange,
}: {
  total: number;
  label: string;
  children: (start: number, end: number) => ReactNode;
  onOffsetChange?: (offset: number) => void;
}) {
  const t = useText();
  const [selected, select] = useState(1);
  const pages = Math.max(1, Math.ceil(total / pageSize));
  const page = Math.min(selected, pages);
  const start = (page - 1) * pageSize;
  const end = Math.min(start + pageSize, total);
  const status = useRef<HTMLSpanElement>(null);
  const input = useRef<HTMLInputElement>(null);
  const requested = useRef(false);
  useLayoutEffect(() => {
    // Clamp immediately so a shrinking list never presents an empty page or
    // jumps back to a previously selected index on the next background poll.
    if (selected !== page) {
      select(page);
      onOffsetChange?.(start);
    }
    if (requested.current) {
      requested.current = false;
      status.current?.focus();
    }
  }, [selected, page, start, onOffsetChange]);
  function move(next: number) {
    if (!Number.isInteger(next) || next === page || next < 1 || next > pages)
      return;
    requested.current = true;
    select(next);
    onOffsetChange?.((next - 1) * pageSize);
  }
  if (pages === 1) return <>{children(start, end)}</>;
  return (
    <>
      <nav className="pagination" aria-label={label + " · " + t("Pagination")}>
        <button
          type="button"
          disabled={page === 1}
          onClick={() => move(page - 1)}
        >
          <ChevronLeft aria-hidden />
          {t("Previous page")}
        </button>
        <form
          onSubmit={(event) => {
            event.preventDefault();
            if (input.current) move(input.current.valueAsNumber);
          }}
        >
          <input
            ref={input}
            key={page}
            type="number"
            aria-label={t("Page number")}
            required
            min={1}
            max={pages}
            step={1}
            defaultValue={page}
          />
          <button>{t("Go to page")}</button>
        </form>
        <button
          type="button"
          disabled={page === pages}
          onClick={() => move(page + 1)}
        >
          {t("Next page")}
          <ChevronRight aria-hidden />
        </button>
        <span ref={status} role="status" aria-atomic="true" tabIndex={-1}>
          {t("Page")} {page} {t("of")} {pages} · {start + 1}–{end} {t("of")}{" "}
          {total}
        </span>
      </nav>
      {children(start, end)}
      <button
        type="button"
        className="link page-return"
        onClick={() => input.current?.focus()}
      >
        <ArrowUp aria-hidden />
        {t("Back to page controls")}
      </button>
    </>
  );
}
