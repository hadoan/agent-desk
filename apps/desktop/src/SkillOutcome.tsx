import { useContext } from "react";
import type { SkillCheck } from "./generated";
import { Locale } from "./i18n";
import { Json } from "./ui";

const words = {
  "Expected outcome": ["Erwartetes Ergebnis", "Kết quả mong đợi"],
  "Describe what a correct answer should accomplish. Use sanitized data only.":
    [
      "Beschreibe, was eine richtige Antwort leisten soll. Verwende nur bereinigte Daten.",
      "Mô tả yêu cầu đối với câu trả lời đúng. Chỉ dùng dữ liệu đã loại bỏ thông tin nhạy cảm.",
    ],
  "Owner assessment": [
    "Bewertung durch den Inhaber",
    "Đánh giá của chủ sở hữu",
  ],
  "Apply this revision to the example yourself. Compare your sanitized answer with the expected outcome. No model runs.":
    [
      "Wende diese Version selbst auf das Beispiel an. Vergleiche deine bereinigte Antwort mit dem erwarteten Ergebnis. Es wird kein Modell ausgeführt.",
      "Tự áp dụng bản sửa đổi này cho ví dụ. So sánh câu trả lời đã loại bỏ thông tin nhạy cảm với kết quả mong đợi. Không chạy mô hình.",
    ],
  "Example answer": ["Beispielantwort", "Câu trả lời mẫu"],
  "Assessment rationale": ["Begründung der Bewertung", "Lý do đánh giá"],
  "Does the answer meet the expected outcome?": [
    "Entspricht die Antwort dem erwarteten Ergebnis?",
    "Câu trả lời có đáp ứng kết quả mong đợi không?",
  ],
  "Meets the outcome": ["Ergebnis erreicht", "Đạt yêu cầu"],
  "Falls short": ["Ergebnis verfehlt", "Chưa đạt yêu cầu"],
  "This assessment is final. A failed assessment requires a new revision.": [
    "Diese Bewertung ist endgültig. Bei einem Fehlschlag ist eine neue Version erforderlich.",
    "Đánh giá này là quyết định cuối cùng. Nếu không đạt, cần có bản sửa đổi mới.",
  ],
  "Record assessment": ["Bewertung speichern", "Ghi nhận đánh giá"],
};

export function useOutcomeText() {
  const language = useContext(Locale);
  return (key: keyof typeof words) =>
    language === "en" ? key : words[key][language === "de" ? 0 : 1];
}

export function ExpectedOutcome() {
  const t = useOutcomeText();
  return (
    <label className="wide">
      {t("Expected outcome")}
      <textarea name="outcome" required />
      <small>
        {t(
          "Describe what a correct answer should accomplish. Use sanitized data only.",
        )}
      </small>
    </label>
  );
}

export function OutcomeEvidence({ check }: { check: SkillCheck }) {
  const t = useOutcomeText();
  const evidence = check.evaluation;
  return (
    <>
      <p>{t("Expected outcome")}</p>
      <Json value={check.outcome} />
      {evidence && (
        <>
          <h4>
            {t("Owner assessment")} ·{" "}
            {t(evidence.passed ? "Meets the outcome" : "Falls short")}
          </h4>
          <p>{t("Example answer")}</p>
          <Json value={evidence.output} />
          <p>{t("Assessment rationale")}</p>
          <Json value={evidence.reason} />
          {!evidence.passed && (
            <p role="alert">
              {t(
                "This assessment is final. A failed assessment requires a new revision.",
              )}
            </p>
          )}
        </>
      )}
    </>
  );
}

export function AssessmentFields() {
  const t = useOutcomeText();
  return (
    <>
      <p className="wide">
        {t(
          "Apply this revision to the example yourself. Compare your sanitized answer with the expected outcome. No model runs.",
        )}
      </p>
      <label className="wide">
        {t("Example answer")}
        <textarea name="output" required />
      </label>
      <label className="wide">
        {t("Assessment rationale")}
        <textarea name="reason" required />
      </label>
      <label className="wide">
        {t("Does the answer meet the expected outcome?")}
        <select name="verdict" required defaultValue="">
          <option value="" disabled>
            —
          </option>
          <option value="pass">{t("Meets the outcome")}</option>
          <option value="fail">{t("Falls short")}</option>
        </select>
      </label>
      <p className="wide">
        {t(
          "This assessment is final. A failed assessment requires a new revision.",
        )}
      </p>
    </>
  );
}
