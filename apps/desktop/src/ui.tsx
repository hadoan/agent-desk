import { useEffect, useRef, useState, type ReactNode } from "react";
import { faultInfo, problem } from "./api";
import { ArrowRight, Inbox, X } from "lucide-react";
import { useText } from "./i18n";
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
      Agent Desk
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
export function Modal({
  title,
  close,
  children,
}: {
  title: string;
  close: () => void;
  children: ReactNode;
}) {
  const dialog = useRef<HTMLDialogElement>(null);
  const t = useText();
  useEffect(() => {
    const el = dialog.current!;
    el.showModal();
    return () => el.close();
  }, []);
  return (
    <dialog
      aria-label={title}
      ref={dialog}
      onCancel={(e) => {
        e.preventDefault();
        close();
      }}
    >
      <header>
        <h2>{title}</h2>
        <button
          type="button"
          className="flat"
          onClick={close}
          aria-label={t("Close")}
        >
          <X />
        </button>
      </header>
      {children}
    </dialog>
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
  const props = { name, required, defaultValue: v, placeholder };
  return (
    <label className={kind === "area" ? "wide" : ""}>
      {t(label)}
      {required ? " *" : ""}
      {options ? (
        <select {...props}>
          {(!required || !v) && <option value="">—</option>}
          {options.map((o) => (
            <option key={o} value={o}>
              {["manager", "owner", "task", "agent", "skill"].includes(name) ||
              (name === "scope" && !["shared", "private"].includes(o))
                ? o
                : t(o)}
            </option>
          ))}
        </select>
      ) : kind === "area" ? (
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
export function Alert({ error }: { error: unknown }) {
  const t = useText();
  return error ? (
    <p role="alert">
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
