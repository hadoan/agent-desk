import {
  useId,
  useLayoutEffect,
  useRef,
  useState,
  type ReactNode,
} from "react";
import { faultInfo, problem } from "./api";
import { ArrowRight, Inbox, X } from "lucide-react";
import { useText } from "./i18n";
import { pageSize } from "./Pagination";
export function Brand() {
  return (
    <div className="brand">
      <svg aria-hidden viewBox="0 0 32 32">
        <rect width="32" height="32" rx="8" fill="#6ce2bd" />
        <path
          fill="#123d36"
          d="M5 23 14 7h5l-9 16zm8 0 3-5h7l3 5zm5-8 3-5 3 5z"
        />
      </svg>
      <span>
        Agent Desk <small>by Corely</small>
      </span>
    </div>
  );
}
export function Empty({ label = "No entries yet" }: { label?: string }) {
  const t = useText();
  return (
    <div className="empty">
      <Inbox size={24} />
      {t(label)}
    </div>
  );
}
export function Badge({ children }: { children: string }) {
  const t = useText();
  return children ? (
    <span className="badge" data-status={children}>
      {t(children.replaceAll("_", " "))}
    </span>
  ) : null;
}
export function Avatar({ id }: { id: string }) {
  return (
    <span
      aria-hidden
      className={
        "avatar tone" +
        (id.split("").reduce((n, c) => n + c.charCodeAt(0), 0) % 5)
      }
    >
      {id.slice(0, 2).toUpperCase()}
    </span>
  );
}
export function Card({
  title,
  open,
  children,
}: {
  title: string;
  open?: () => void;
  children: ReactNode;
}) {
  const t = useText();
  return (
    <section className="card">
      <header>
        <h2>{t(title)}</h2>
        {open && (
          <button
            className="link"
            aria-label={t("View all") + " · " + t(title)}
            onClick={open}
          >
            {t("View all")} <ArrowRight />
          </button>
        )}
      </header>
      {children}
    </section>
  );
}
// Native showModal makes the background inert. Re-evaluate the boundaries on
// each Tab so expanding details or disabling a fieldset changes the cycle.
function dialogControls(dialog: HTMLDialogElement) {
  return Array.from(
    dialog.querySelectorAll<HTMLElement>(
      'button,input:not([type="hidden"]),select,textarea,summary,a[href],[tabindex]',
    ),
  ).filter((control) => {
    if (
      control.tabIndex < 0 ||
      control.matches(":disabled") ||
      control.closest("[hidden],[inert]")
    )
      return false;
    const closed = control.closest("details:not([open])");
    if (
      closed &&
      (!control.matches("summary") ||
        control.parentElement !== closed ||
        closed.parentElement?.closest("details:not([open])"))
    )
      return false;
    return control.checkVisibility?.({ visibilityProperty: true }) ?? true;
  });
}
export function Modal({
  title,
  close,
  children,
  busy,
  focusField,
}: {
  title: string;
  close: () => void;
  children: ReactNode;
  busy: boolean;
  focusField: boolean;
}) {
  const dialog = useRef<HTMLDialogElement>(null);
  const dismiss = useRef<HTMLButtonElement>(null);
  const heading = useId();
  const t = useText();
  useLayoutEffect(() => {
    const el = dialog.current!;
    el.showModal();
    const firstField = () =>
      dialogControls(el).find((control) =>
        control.matches(
          "input:not([readonly]),textarea:not([readonly]),select",
        ),
      );
    const input = focusField && firstField();
    (input || dismiss.current)?.focus();
    let observer: MutationObserver | undefined;
    if (focusField && !input && el.querySelector("[data-editor-loading]")) {
      observer = new MutationObserver(() => {
        if (el.querySelector("[data-editor-loading]")) return;
        observer?.disconnect();
        if (document.activeElement === dismiss.current) firstField()?.focus();
      });
      observer.observe(el, { childList: true, subtree: true });
    }
    return () => {
      observer?.disconnect();
      el.close();
    };
  }, [focusField]);
  useLayoutEffect(() => {
    // Disabling a focused control during a save otherwise leaves focus on
    // the document body in WebView2.
    if (busy) dismiss.current?.focus();
  }, [busy]);
  return (
    <dialog
      aria-modal="true"
      aria-labelledby={heading}
      closedby={busy ? "none" : "any"}
      ref={dialog}
      onKeyDown={(event) => {
        if (
          event.key !== "Tab" ||
          event.defaultPrevented ||
          event.metaKey ||
          event.altKey ||
          event.ctrlKey
        )
          return;
        const controls = dialogControls(event.currentTarget);
        const first = controls[0],
          last = controls.at(-1);
        if (!first || !last) return;
        if (event.target === (event.shiftKey ? first : last)) {
          event.preventDefault();
          (event.shiftKey ? last : first).focus();
        }
      }}
      onCancel={(e) => {
        e.preventDefault();
        if (!busy) close();
      }}
    >
      <header>
        <h2 id={heading}>{title}</h2>
        {busy && <span role="status">{t("Saving…")}</span>}
        <button
          ref={dismiss}
          type="button"
          className="flat"
          aria-disabled={busy}
          onClick={busy ? undefined : close}
          aria-label={t("Close")}
        >
          <X />
        </button>
      </header>
      {children}
    </dialog>
  );
}
// The filter is deliberately unnamed. Only the native select participates in
// form submission, including when its active choice is outside the results.
export function OptionSelect({
  label,
  name,
  options,
  value,
  select,
  describe,
  required = false,
  blank = true,
  hint,
}: {
  label: string;
  name?: string;
  options: string[];
  value: string;
  select: (id: string) => void;
  describe?: (id: string) => string;
  required?: boolean;
  blank?: boolean;
  hint?: string;
}) {
  const t = useText();
  const [filter, search] = useState("");
  const large = options.length > pageSize;
  const selected = options.includes(value) ? value : "";
  const term = large ? filter.trim().toLowerCase() : "";
  const matches = term
    ? options.filter(
        (id) =>
          id.toLowerCase().includes(term) ||
          describe?.(id).toLowerCase().includes(term),
      )
    : options;
  // Reserve both slots before truncating. Otherwise retaining the selection
  // could displace an exact match sitting at the page boundary.
  const pinned = large
    ? [selected, filter.trim()].filter((id) => id && options.includes(id))
    : [];
  const visible = Array.from(
    new Set([...pinned, ...matches.slice(0, pageSize)]),
  ).slice(0, pageSize);
  const choice = (
    <label>
      {label}
      {required ? " *" : ""}
      <select
        name={name}
        required={required}
        value={selected}
        onChange={(event) => select(event.target.value)}
      >
        {(blank || !selected) && <option value="">—</option>}
        {visible.map((id) => (
          <option key={id} value={id}>
            {describe?.(id) ?? id}
          </option>
        ))}
      </select>
      {hint && <small>{hint}</small>}
    </label>
  );
  if (!large) return choice;
  const count = visible.filter((id) => matches.includes(id)).length;
  return (
    <div>
      <label>
        {t("Filter")} · {label}
        <input
          type="search"
          autoComplete="off"
          value={filter}
          onChange={(event) => search(event.target.value)}
          onKeyDown={(event) => {
            if (event.key === "Enter" && !event.nativeEvent.isComposing)
              event.preventDefault();
            if (event.key === "Escape" && filter) {
              event.preventDefault();
              search("");
            }
          }}
        />
      </label>
      <small role="status">
        {matches.length
          ? count + " " + t("of") + " " + matches.length
          : t("No results")}
      </small>
      {choice}
    </div>
  );
}
export function Field({
  label,
  name,
  value,
  options,
  required = false,
  kind = "text",
  locked,
  hint,
  placeholder,
}: {
  label: string;
  name: string;
  value?: string | number | boolean;
  options?: string[];
  required?: boolean;
  kind?: string;
  locked?: boolean;
  hint?: string;
  placeholder?: string;
}) {
  const t = useText(),
    v = String(value ?? "");
  const [selection, choose] = useState<string>();
  if (options)
    return (
      <OptionSelect
        label={t(label)}
        name={name}
        options={options}
        value={selection ?? v}
        select={choose}
        describe={(o) =>
          ["manager", "owner", "task", "agent", "skill"].includes(name) ||
          (name === "scope" && !["shared", "private"].includes(o))
            ? o
            : t(o)
        }
        required={required}
        blank={!required || !v}
        hint={hint && t(hint)}
      />
    );
  const props = { name, required, defaultValue: v, placeholder };
  return (
    <label className={kind === "area" ? "wide" : ""}>
      {t(label)}
      {required ? " *" : ""}
      {kind === "area" ? (
        <textarea {...props} rows={6} maxLength={32768} readOnly={locked} />
      ) : (
        <input
          {...props}
          readOnly={locked}
          type={kind}
          min={kind === "number" ? 0 : undefined}
          maxLength={1024}
        />
      )}
      {hint && <small>{t(hint)}</small>}
    </label>
  );
}
export function Json({ value }: { value: unknown }) {
  return (
    <pre>
      {typeof value === "string" ? value : JSON.stringify(value, null, 2)}
    </pre>
  );
}
export function Alert({
  error,
  focus = false,
}: {
  error: unknown;
  focus?: boolean;
}) {
  const t = useText();
  const alert = useRef<HTMLParagraphElement>(null);
  useLayoutEffect(() => {
    if (error && focus) alert.current?.focus();
  }, [error, focus]);
  return error ? (
    <p role="alert" ref={alert} tabIndex={focus ? -1 : undefined}>
      {t(problem(error))}
      <Reference id={faultInfo(error)?.correlation} />
    </p>
  ) : null;
}
function Reference({ id }: { id?: string }) {
  const t = useText();
  return id ? (
    <small>
      {t("Error reference")} · <bdi>{id}</bdi>
    </small>
  ) : null;
}
// Sensitive screens supply a local explanation instead of the transport
// message. Keep only the explanation and a validated reference in React state.
export function useWarning() {
  const [warning, set] = useState<{ label: string; reference?: string }>({
    label: "",
  });
  const fail = (label: string, error?: unknown) =>
    set({ label, reference: faultInfo(error)?.correlation });
  return [
    warning.label,
    fail,
    <Reference key="reference" id={warning.reference} />,
  ] as const;
}
