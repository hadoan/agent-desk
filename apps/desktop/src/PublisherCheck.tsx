import { useContext, useRef, useState } from "react";
import { call, entries, values, type CommandArgs, type Save } from "./api";
import type { Responses } from "./generated";
import { Locale, useText } from "./i18n";
import { Alert } from "./ui";

type Proof = Responses["verify-publisher"];
type Checked = {
  kind: "verified";
  proof: Proof;
  source: CommandArgs<"verify-publisher">;
};
type Result =
  | { kind: "checking" }
  | { kind: "failed"; error: unknown }
  | { kind: "invalid"; reason: keyof typeof translations }
  | Checked;

const translations = {
  "Check publisher signature offline": [
    "Herausgebersignatur offline prüfen",
    "Kiểm tra chữ ký nhà phát hành ngoại tuyến",
  ],
  "Get the publisher’s public key from an independent, trusted source. Never enter a private key.":
    [
      "Beziehen Sie den öffentlichen Schlüssel des Herausgebers aus einer unabhängigen, vertrauenswürdigen Quelle. Geben Sie niemals einen privaten Schlüssel ein.",
      "Lấy khóa công khai của nhà phát hành từ nguồn độc lập đáng tin cậy. Không nhập khóa riêng tư.",
    ],
  "This check does not import the archive, trust the publisher or approve a skill.":
    [
      "Diese Prüfung importiert das Archiv nicht, erteilt keine Vertrauensstellung und genehmigt keine Fähigkeit.",
      "Kiểm tra này không nhập tệp, không cấp tín nhiệm cho nhà phát hành và không phê duyệt kỹ năng.",
    ],
  "Archive path (.adskill)": [
    "Archivpfad (.adskill)",
    "Đường dẫn tệp (.adskill)",
  ],
  "Signed JSON manifest": ["Signiertes JSON-Manifest", "Bản kê JSON đã ký"],
  "Paste the complete manifest, up to 2,048 UTF-8 bytes.": [
    "Vollständiges Manifest einfügen, maximal 2.048 UTF-8-Byte.",
    "Dán toàn bộ bản kê, tối đa 2.048 byte UTF-8.",
  ],
  "Trusted Ed25519 public key": [
    "Vertrauenswürdiger öffentlicher Ed25519-Schlüssel",
    "Khóa công khai Ed25519 đáng tin cậy",
  ],
  "Enter exactly 64 lowercase hexadecimal characters.": [
    "Geben Sie genau 64 Hexadezimalzeichen in Kleinbuchstaben ein.",
    "Nhập đúng 64 ký tự thập lục phân viết thường.",
  ],
  "Verify signature": ["Signatur prüfen", "Xác minh chữ ký"],
  "Checking signature…": ["Signatur wird geprüft…", "Đang kiểm tra chữ ký…"],
  "The result does not match this manifest. Verify the archive again.": [
    "Das Ergebnis passt nicht zum Manifest. Prüfen Sie das Archiv erneut.",
    "Kết quả không khớp với bản kê. Hãy kiểm tra lại tệp.",
  ],
  "Signature verified for the supplied archive and key.": [
    "Signatur für das angegebene Archiv und den Schlüssel bestätigt.",
    "Đã xác minh chữ ký cho tệp và khóa đã cung cấp.",
  ],
  Publisher: ["Herausgeber", "Nhà phát hành"],
  "Skill ID for import": ["Fähigkeits-ID für den Import", "Mã kỹ năng để nhập"],
  "Import verified copy for review": [
    "Geprüfte Kopie zur Freigabe importieren",
    "Nhập bản đã xác minh để xét duyệt",
  ],
  "Package SHA-256": ["SHA-256 des Pakets", "SHA-256 của gói"],
  "Key fingerprint (SHA-256)": [
    "Schlüsselfingerabdruck (SHA-256)",
    "Dấu vân tay khóa (SHA-256)",
  ],
  "Compare the publisher, version and package digest with your records. Verify again if the file changes. Import and review separately.":
    [
      "Vergleichen Sie Herausgeber, Version und Paketprüfsumme mit Ihren Unterlagen. Prüfen Sie die Datei nach Änderungen erneut. Import und Freigabe erfolgen separat.",
      "Đối chiếu nhà phát hành, phiên bản và mã băm gói với hồ sơ của bạn. Xác minh lại nếu tệp thay đổi. Nhập và duyệt riêng.",
    ],
};

const hex = /^[0-9a-f]{64}$/;
function matches(proof: Proof, manifest: string) {
  // The trusted process verifies the signature. Only display its proof against
  // the exact visible claims, without rewriting the signed JSON before IPC.
  let claim: unknown;
  try {
    claim = JSON.parse(manifest);
  } catch {
    return false;
  }
  return (
    !!claim &&
    typeof claim === "object" &&
    "publisher" in claim &&
    claim.publisher === proof.publisher &&
    "version" in claim &&
    claim.version === proof.version &&
    "name" in claim &&
    claim.name === proof.name &&
    "digest" in claim &&
    claim.digest === proof.digest &&
    hex.test(proof.digest) &&
    hex.test(proof.key_fingerprint) &&
    [proof.publisher, proof.version, proof.name].every(
      (value) =>
        typeof value === "string" &&
        value.trim() &&
        !/\p{Bidi_Control}/u.test(value),
    )
  );
}

export function PublisherCheck({
  workspace,
  save,
}: {
  workspace: string;
  save: Save;
}) {
  const language = useContext(Locale);
  const common = useText();
  const t = (key: keyof typeof translations) =>
    language === "en" ? key : translations[key][language === "de" ? 0 : 1];
  const [result, set] = useState<Result>();
  const revision = useRef(0);
  function invalidate() {
    revision.current++;
    set(undefined);
  }
  async function check(form: HTMLFormElement) {
    if (result?.kind === "checking") return;
    const request = ++revision.current;
    const args = values(form)("archive", "manifest", "public_key");
    if (new TextEncoder().encode(args.manifest).length > 2048) {
      set({
        kind: "invalid",
        reason: "Paste the complete manifest, up to 2,048 UTF-8 bytes.",
      });
      return;
    }
    if (!hex.test(args.public_key)) {
      set({
        kind: "invalid",
        reason: "Enter exactly 64 lowercase hexadecimal characters.",
      });
      return;
    }
    set({ kind: "checking" });
    try {
      const proof = await call(workspace, "verify-publisher", args);
      if (revision.current !== request) return;
      if (!matches(proof, args.manifest)) {
        set({
          kind: "invalid",
          reason:
            "The result does not match this manifest. Verify the archive again.",
        });
        return;
      }
      set({ kind: "verified", proof, source: args });
    } catch (error) {
      if (revision.current === request) set({ kind: "failed", error });
    }
  }
  const checking = result?.kind === "checking";
  return (
    <details>
      <summary>{t("Check publisher signature offline")}</summary>
      <p>
        {t(
          "This check does not import the archive, trust the publisher or approve a skill.",
        )}
      </p>
      <form
        className="fields"
        autoComplete="off"
        aria-busy={checking}
        onChange={invalidate}
        onSubmit={(event) => {
          event.preventDefault();
          void check(event.currentTarget);
        }}
      >
        <label className="wide">
          {t("Archive path (.adskill)")}
          <input required name="archive" spellCheck={false} />
        </label>
        <label className="wide">
          {t("Signed JSON manifest")}
          <textarea required name="manifest" rows={5} spellCheck={false} />
          <small>
            {t("Paste the complete manifest, up to 2,048 UTF-8 bytes.")}
          </small>
        </label>
        <p className="wide warn">
          {t(
            "Get the publisher’s public key from an independent, trusted source. Never enter a private key.",
          )}
        </p>
        <label className="wide">
          {t("Trusted Ed25519 public key")}
          <input
            required
            name="public_key"
            autoCapitalize="off"
            spellCheck={false}
          />
          <small>
            {t("Enter exactly 64 lowercase hexadecimal characters.")}
          </small>
        </label>
        <div className="actions wide">
          <button disabled={checking}>
            {t(checking ? "Checking signature…" : "Verify signature")}
          </button>
        </div>
      </form>
      {result?.kind === "failed" && <Alert error={result.error} />}
      {result?.kind === "invalid" && <p role="alert">{t(result.reason)}</p>}
      {result?.kind === "verified" && (
        <section>
          <p role="status">
            {t("Signature verified for the supplied archive and key.")}
          </p>
          <dl className="facts">
            <dt>{t("Publisher")}</dt>
            <dd>
              <bdi>{result.proof.publisher}</bdi>
            </dd>
            <dt>{common("Name")}</dt>
            <dd>
              <bdi>{result.proof.name}</bdi>
            </dd>
            <dt>{common("Version")}</dt>
            <dd>{result.proof.version}</dd>
            <dt>{t("Package SHA-256")}</dt>
            <dd>{result.proof.digest}</dd>
            <dt>{t("Key fingerprint (SHA-256)")}</dt>
            <dd>{result.proof.key_fingerprint}</dd>
          </dl>
          <p>
            {t(
              "Compare the publisher, version and package digest with your records. Verify again if the file changes. Import and review separately.",
            )}
          </p>
          <form
            className="fields"
            autoComplete="off"
            onSubmit={(event) => {
              event.preventDefault();
              const { id } = values(event.currentTarget)("id");
              invalidate();
              void save("skill", {
                id,
                ...result.source,
                expected_digest: result.proof.digest,
              });
            }}
          >
            <label className="wide">
              {t("Skill ID for import")}
              <input required name="id" spellCheck={false} />
            </label>
            <div className="actions wide">
              <button>{t("Import verified copy for review")}</button>
            </div>
          </form>
        </section>
      )}
      <PublisherControls
        workspace={workspace}
        save={save}
        checked={result?.kind === "verified" ? result : undefined}
      />
    </details>
  );
}

function PublisherControls({
  workspace,
  save,
  checked,
}: {
  workspace: string;
  save: Save;
  checked?: Checked;
}) {
  const t = useText();
  const [policy, setPolicy] = useState<Responses["publisher-keys"]>();
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<unknown>();
  async function load() {
    if (busy) return;
    setBusy(true);
    setPolicy(undefined);
    setError(undefined);
    try {
      setPolicy(await call(workspace, "publisher-keys", {}));
    } catch (reason) {
      setError(reason);
    } finally {
      setBusy(false);
    }
  }
  const fingerprint = checked?.proof.key_fingerprint;
  const trusted =
    policy &&
    checked &&
    policy.trusted[checked.proof.publisher] === fingerprint;
  const revoked = policy && fingerprint && policy.revoked.includes(fingerprint);
  return (
    <section>
      <h3>{t("Publisher keys")}</h3>
      <p>
        {t(
          "After the first trust or revocation, every archive import in this workspace requires a signed release from a trusted key.",
        )}
      </p>
      <button type="button" disabled={busy} onClick={() => void load()}>
        {t("Load publisher keys")}
      </button>
      <Alert error={error} />
      {policy && (
        <>
          <h4>{t("Trusted publishers")}</h4>
          {Object.keys(policy.trusted).length === 0 && (
            <p>{t("No entries yet")}</p>
          )}
          {entries(policy.trusted).map(([name, key]) => (
            <p key={name}>
              <bdi>{name}</bdi> · <code>{key}</code>
            </p>
          ))}
          <h4>{t("Revoked fingerprints")}</h4>
          {policy.revoked.length === 0 && <p>{t("No entries yet")}</p>}
          {policy.revoked.map((key) => (
            <p key={key}>
              <code>{key}</code>
            </p>
          ))}
          {revoked && (
            <p role="alert">{t("This key was revoked in this workspace.")}</p>
          )}
          {checked && !trusted && !revoked && (
            <form
              className="fields"
              autoComplete="off"
              key={JSON.stringify([
                checked.proof.publisher,
                fingerprint,
                policy.revision,
              ])}
              onSubmit={(event) => {
                event.preventDefault();
                const fields = values(event.currentTarget)(
                  "confirm",
                  "fingerprint",
                );
                if (
                  fields.confirm !== workspace ||
                  fields.fingerprint !== fingerprint
                )
                  return;
                void save("trust-publisher", {
                  ...checked.source,
                  ...fields,
                  publisher: checked.proof.publisher,
                  revision: String(policy.revision),
                });
              }}
            >
              <p className="wide">
                {t(
                  "Independently verify the publisher and retype the exact key fingerprint before trusting it.",
                )}
              </p>
              <label className="wide">
                {t("Confirm trusted fingerprint")}
                <input
                  required
                  name="fingerprint"
                  pattern={fingerprint}
                  spellCheck={false}
                />
              </label>
              <label>
                {t("Workspace ID")} · {workspace}
                <input
                  required
                  name="confirm"
                  pattern={workspace}
                  spellCheck={false}
                />
              </label>
              <button>{t("Trust publisher")}</button>
            </form>
          )}
          <details>
            <summary>{t("Revoke a publisher key")}</summary>
            <p className="warn">
              {t(
                "Revocation permanently blocks this fingerprint here. Existing skill reviews and assignments remain active. Review them separately.",
              )}
            </p>
            <form
              className="fields"
              autoComplete="off"
              key={policy.revision}
              onSubmit={(event) => {
                event.preventDefault();
                const fields = values(event.currentTarget)(
                  "confirm",
                  "fingerprint",
                );
                if (
                  fields.confirm !== workspace ||
                  !hex.test(fields.fingerprint)
                )
                  return;
                void save("revoke-publisher", {
                  ...fields,
                  revision: String(policy.revision),
                });
              }}
            >
              <label className="wide">
                {t("Fingerprint to revoke")}
                <input
                  required
                  name="fingerprint"
                  pattern="[0-9a-f]{64}"
                  spellCheck={false}
                />
              </label>
              <label>
                {t("Workspace ID")} · {workspace}
                <input
                  required
                  name="confirm"
                  pattern={workspace}
                  spellCheck={false}
                />
              </label>
              <button className="danger">{t("Revoke key permanently")}</button>
            </form>
          </details>
        </>
      )}
    </section>
  );
}
