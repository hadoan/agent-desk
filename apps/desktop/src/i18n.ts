import { createContext, useContext } from "react";
export const languages = { en: "English", de: "Deutsch", vi: "Tiếng Việt" };
export type Language = keyof typeof languages;
export const Locale = createContext<Language>("en");
// The document language is updated after render. Use the same context for
// labels and deadlines so a language change updates both on the same frame.
const timestamps: Partial<Record<Language, Intl.DateTimeFormat>> = {};
export function useStamp() {
  const language = useContext(Locale);
  return (seconds: number) => {
    const format = (timestamps[language] ??= new Intl.DateTimeFormat(language, {
      dateStyle: "medium",
      timeStyle: "short",
    }));
    return format.format(seconds * 1000);
  };
}
// History actions can share a wire name with a team permission or run state.
export function useEventText() {
  const language = useContext(Locale);
  const t = useText();
  return (key: string) => {
    if (language === "en") return key;
    if (key === "release") return t("Task released");
    if (key === "handoff") return t("Handoff sent");
    return t(key);
  };
}
export function useText() {
  const lang = useContext(Locale);
  return (source: string) =>
    lang === "en"
      ? source
      : (dictionary[source]?.[lang === "de" ? 0 : 1] ?? source);
}
const dictionary: Record<string, string[]> = Object.fromEntries(
  `
Today|Heute|Hôm nay
Live team|Teamübersicht|Nhóm trực tiếp
Needs you|Ihre Entscheidung|Cần bạn xử lý
Agent home|Profil|Trang tác nhân
Recent runs|Letzte Läufe|Lượt chạy gần đây
assigned|Zugewiesen|Đã giao
Review handoff|Übergabe prüfen|Kiểm tra bàn giao
Inspect transmission|Übertragung prüfen|Kiểm tra lần gửi
The active host did not confirm CLI compatibility. Check agentdesk host and inspect state before retrying. Quit the old desktop or stop the old worker, then use matching builds.|Der aktive Host hat die CLI-Kompatibilität nicht bestätigt. Prüfen Sie agentdesk host und den aktuellen Stand. Beenden Sie die alte App oder den alten Worker und verwenden Sie passende Versionen.|Máy chủ chưa xác nhận tương thích CLI. Kiểm tra agentdesk host và trạng thái trước khi thử lại. Thoát ứng dụng hoặc dừng tiến trình cũ và dùng các bản tương thích.
Open the matching Windows desktop with the same data directory before using desktop controls.|Öffnen Sie die passende Windows-App mit demselben Datenverzeichnis, bevor Sie die Desktopsteuerung verwenden.|Mở ứng dụng Windows tương thích với cùng thư mục dữ liệu trước khi dùng điều khiển máy tính.
Start agentdesk worker start in a second terminal for this workspace, or open the matching desktop before sending.|Führen Sie agentdesk worker start in einem zweiten Terminal für diesen Arbeitsbereich aus oder öffnen Sie die passende Desktop-App vor dem Senden.|Chạy agentdesk worker start trong terminal thứ hai cho không gian này hoặc mở ứng dụng tương thích trước khi gửi.
Objectives|Ziele|Mục tiêu
Autonomous task selection|Eigenständige Aufgabenwahl|Tự chọn nhiệm vụ
An idle agent can choose an open task for this objective or wait. A valid choice claims the task and prepares work automatically. Each decision and each task costs one run.|Ein freier Agent kann eine offene Aufgabe für dieses Ziel wählen oder warten. Eine gültige Wahl übernimmt die Aufgabe und bereitet die Arbeit automatisch vor. Jede Entscheidung und jede Aufgabe verbraucht einen Lauf.|Tác nhân rảnh có thể chọn nhiệm vụ đang mở cho mục tiêu này hoặc chờ. Lựa chọn hợp lệ sẽ tự nhận và chuẩn bị việc. Mỗi quyết định và mỗi nhiệm vụ dùng một lượt chạy.
Agents can respond once to new messages while the evidence stays the same. Further replies wait for new work, results or manual input. Automatic Codex requests require team authorization in the CLI.|Bei unverändertem Stand können Agenten einmal auf neue Nachrichten reagieren. Weitere Antworten warten auf neue Aufgaben, Ergebnisse oder manuelle Eingaben. Automatische Codex-Anfragen erfordern eine Teamfreigabe in der CLI.|Khi dữ liệu không đổi, tác nhân có thể phản hồi tin nhắn mới một lần. Các phản hồi tiếp theo chờ công việc, kết quả hoặc thông tin thủ công mới. Yêu cầu Codex tự động cần được cấp quyền cho nhóm trong CLI.
Work runs|Arbeitsläufe|Lượt thực hiện công việc
Task selections|Aufgabenauswahl|Lượt chọn nhiệm vụ
Lead assessments|Bewertungen der Leitung|Lượt đánh giá của trưởng nhóm
Show selection history|Auswahlverlauf anzeigen|Hiện lịch sử chọn nhiệm vụ
Hide selection history|Auswahlverlauf ausblenden|Ẩn lịch sử chọn nhiệm vụ
Automatic Codex until|Codex automatisch bis|Codex tự động đến
Codex run ceiling|Codex-Ausführungslimit|Giới hạn lượt chạy Codex
Shared runs left|Verbleibende gemeinsame Läufe|Lượt chạy chung còn lại
May create tasks|Darf Aufgaben erstellen|Được tạo nhiệm vụ
Decisions left|Übrige Entscheidungen|Số quyết định còn lại
No claim was made. Check the decision, available tasks, permissions and limits before enabling again.|Keine Aufgabe übernommen. Prüfen Sie Entscheidung, verfügbare Aufgaben, Berechtigungen und Limits vor dem erneuten Aktivieren.|Chưa nhận nhiệm vụ. Kiểm tra quyết định, nhiệm vụ khả dụng, quyền và giới hạn trước khi bật lại.
Open decision|Entscheidung öffnen|Mở quyết định
Stop selection|Auswahl stoppen|Dừng lựa chọn
At least two remaining runs are needed to start selection.|Für die Auswahl müssen noch mindestens zwei Läufe verfügbar sein.|Cần ít nhất hai lượt chạy còn lại để bắt đầu lựa chọn.
Selecting agent|Auswählender Agent|Tác nhân chọn việc
Decision limit|Entscheidungslimit|Giới hạn quyết định
Confirm automatic claims|Automatische Übernahme bestätigen|Xác nhận tự nhận nhiệm vụ
Enable selection|Auswahl aktivieren|Bật lựa chọn
The worker rechecks this decision before automatically claiming a task. A null task means wait. This response cannot authorize delivery.|Der Worker prüft die Entscheidung vor der automatischen Übernahme. Ein null-Wert bedeutet warten. Die Antwort kann keine Zustellung freigeben.|Tiến trình kiểm tra lại quyết định trước khi tự nhận nhiệm vụ. Giá trị null nghĩa là chờ. Phản hồi không thể cho phép gửi ra ngoài.
Return JSON with task (an offered ID or null), reason and optional skills or messages. Check Preview for eligible tasks and teammates.|Antworten Sie mit JSON mit task (angebotene ID oder null), reason und optional skills oder messages. Die Vorschau zeigt Aufgaben und Teammitglieder.|Trả về JSON có task (ID được đề xuất hoặc null), reason và tùy chọn skills hoặc messages. Xem trước để biết nhiệm vụ và đồng đội phù hợp.
Agent conversation|Agentengespräch|Trao đổi giữa các tác nhân
Internal messages give teammates context for their next decision. They do not assign work or contact anyone outside this workspace.|Interne Nachrichten liefern Kontext für die nächste Entscheidung. Sie weisen keine Arbeit zu und kontaktieren niemanden außerhalb des Arbeitsbereichs.|Tin nhắn nội bộ cung cấp bối cảnh cho quyết định tiếp theo. Tin nhắn không giao việc hay liên hệ bên ngoài không gian này.
Agent decision|Agentenentscheidung|Quyết định của tác nhân
Manual message|Manuelle Nachricht|Tin nhắn thủ công
Reply|Antworten|Trả lời
From agent|Von Agent|Từ tác nhân
To agent|An Agent|Đến tác nhân
Send internally|Intern senden|Gửi nội bộ
Whole team|Gesamtes Team|Cả nhóm
Workspace owner|Inhaber des Arbeitsbereichs|Chủ không gian làm việc
Final plan|Endgültiger Plan|Kế hoạch cuối cùng
Earlier plan|Früherer Plan|Kế hoạch trước đó
Post as the final plan|Als endgültigen Plan veröffentlichen|Đăng làm kế hoạch cuối cùng
Messages to the whole team form this objective's group chat. Every eligible agent reads it before its next decision. The lead closes a discussion with the final plan.|Nachrichten an das gesamte Team bilden den Gruppenchat dieses Ziels. Jeder berechtigte Agent liest ihn vor seiner nächsten Entscheidung. Die Leitung schließt eine Diskussion mit dem endgültigen Plan ab.|Tin nhắn gửi cả nhóm tạo thành cuộc trò chuyện nhóm của mục tiêu này. Mỗi tác nhân đủ điều kiện đọc nó trước quyết định tiếp theo. Trưởng nhóm kết thúc thảo luận bằng kế hoạch cuối cùng.
A plan coordinates the team. It assigns no task and grants no authority.|Ein Plan koordiniert das Team. Er weist keine Aufgabe zu und erteilt keine Befugnis.|Kế hoạch giúp điều phối nhóm. Kế hoạch không giao nhiệm vụ và không cấp quyền hạn.
Execution harness|Ausführungsumgebung|Bộ thực thi
Target|Zielwert|Mục tiêu
Filter by agent|Nach Agent filtern|Lọc theo tác nhân
All agents|Alle Agenten|Tất cả tác nhân
Run idle agents within budget|Wartende Agenten im Budget starten|Chạy tác nhân đang chờ trong ngân sách
Tool permissions|Werkzeugberechtigungen|Quyền công cụ
Uses left|Verbleibende Einsätze|Số lần còn lại
Inactive|Inaktiv|Không hoạt động
Complete task on a passing check|Aufgabe bei erfolgreicher Prüfung abschließen|Hoàn tất nhiệm vụ khi kiểm tra đạt
Authorize a tool|Werkzeug freigeben|Cấp quyền cho công cụ
Applies to future work on this objective. Trusted programs run with your local account permissions. Review the exact tool, destination and limit.|Gilt für künftige Arbeiten an diesem Ziel. Vertrauenswürdige Programme laufen mit den Rechten Ihres lokalen Kontos. Prüfen Sie Werkzeug, Ziel und Limit.|Áp dụng cho công việc tiếp theo của mục tiêu này. Chương trình được tin cậy chạy với quyền tài khoản cục bộ của bạn. Kiểm tra công cụ, đích và giới hạn.
Tool ID|Werkzeug-ID|Mã công cụ
Purpose|Zweck|Mục đích
Uses|Einsätze|Số lần dùng
Tool recipe (JSON)|Werkzeugkonfiguration (JSON)|Cấu hình công cụ (JSON)
Authority|Berechtigung|Quyền hạn
Local check or edit|Lokale Prüfung oder Bearbeitung|Kiểm tra hoặc chỉnh sửa cục bộ
Exact local commit|Exakter lokaler Commit|Commit cục bộ xác định
External delivery|Externe Übermittlung|Gửi ra bên ngoài
Confirm tool permission|Werkzeugberechtigung bestätigen|Xác nhận quyền công cụ
Review tool permission|Werkzeugberechtigung prüfen|Xem lại quyền công cụ
Execution evidence|Ausführungsnachweise|Bằng chứng thực thi
No tool executions yet.|Noch keine Werkzeugausführungen.|Chưa có lượt thực thi công cụ.
Check receipt|Beleg prüfen|Kiểm tra biên nhận
Baseline|Ausgangswert|Mốc ban đầu
Observed|Gemessen|Đã đo
Remember this result|Ergebnis merken|Ghi nhớ kết quả
Save the measured lesson and execution reference in workspace memory.|Messergebnis und Ausführungsverweis im Arbeitsbereich speichern.|Lưu bài học từ phép đo và mã thực thi vào bộ nhớ không gian làm việc.
Save for this agent|Für diesen Agenten speichern|Lưu cho tác nhân này
Share with workspace|Im Arbeitsbereich teilen|Chia sẻ với không gian làm việc
choosing|Wählt aus|Đang chọn
Delegated work only|Nur delegierte Aufgaben|Chỉ nhận việc được giao
Decision lead|Entscheidungsverantwortung|Người ra quyết định
Assigned to|Zugewiesen an|Giao cho
idle|Wartet auf Änderungen|Đang chờ thay đổi
exhausted|Limit erreicht|Đã hết lượt
Comparison metric (optional)|Vergleichsgröße (optional)|Chỉ số so sánh (tùy chọn)
Context, constraints and open questions|Kontext, Einschränkungen und offene Fragen|Bối cảnh, giới hạn và câu hỏi còn mở
The lead assesses the objective first. Only active team members using Manual or authorized Codex and human teammates can receive assignments.|Die Leitung bewertet zuerst das Ziel. Nur aktive manuelle Agenten, zugelassene Codex-Agenten und menschliche Teammitglieder erhalten Aufgaben.|Tác nhân phụ trách đánh giá mục tiêu trước. Chỉ thành viên đang hoạt động là con người hoặc tác nhân thủ công hay Codex đã được phép mới có thể nhận nhiệm vụ.
Preview brief|Auftrag prüfen|Xem trước yêu cầu
Only the lead gets this brief. Open the task to send it for review or import a response. Nobody else starts until you approve and delegate.|Nur die Leitung erhält diesen Auftrag. Öffnen Sie die Aufgabe zum Senden oder Importieren einer Antwort. Weitere Aufgaben starten erst nach Freigabe und Delegation.|Chỉ tác nhân phụ trách nhận yêu cầu này. Mở nhiệm vụ để gửi hoặc nhập phản hồi. Các thành viên khác chỉ bắt đầu sau khi bạn duyệt và giao việc.
Prepare lead assessment|Bewertung vorbereiten|Chuẩn bị đánh giá
Set an active agent to Manual or Codex in Agents. Demo responses cannot plan objectives.|Stellen Sie unter Agenten einen aktiven Agenten auf Manuell oder Codex. Demoantworten können keine Ziele planen.|Trong mục Tác nhân, đặt một tác nhân đang hoạt động sang Thủ công hoặc Codex. Phản hồi demo không dùng để lập kế hoạch.
Open lead assessment|Bewertung öffnen|Mở đánh giá
The response cannot be delegated. Check the decision format, eligible team and dependencies, or request another assessment.|Die Antwort ist nicht delegierbar. Prüfen Sie Format, Team und Abhängigkeiten oder fordern Sie eine neue Bewertung an.|Không thể giao việc từ phản hồi này. Kiểm tra định dạng, nhóm và quan hệ phụ thuộc hoặc yêu cầu đánh giá lại.
Lead recommendation|Empfehlung der Leitung|Đề xuất của tác nhân phụ trách
Proposed assignments|Vorgeschlagene Aufgaben|Phân công đề xuất
Delegate reviewed work|Geprüfte Aufgaben delegieren|Giao việc đã duyệt
Approve the lead draft before delegating. Check the run limit, permissions and expiry.|Geben Sie den Entwurf vor der Delegation frei. Prüfen Sie Ausführungslimit, Berechtigungen und Ablaufdatum.|Duyệt bản nháp trước khi giao việc. Kiểm tra giới hạn lượt chạy, quyền và thời hạn.
Ask the lead to reassess|Neue Bewertung anfordern|Yêu cầu đánh giá lại
New information or answer|Neue Information oder Antwort|Thông tin mới hoặc câu trả lời
Replace the current assessment|Aktuelle Bewertung ersetzen|Thay thế đánh giá hiện tại
Share an outcome and complete a task|Ergebnis teilen und Aufgabe abschließen|Chia sẻ kết quả và hoàn thành nhiệm vụ
Only share approved information. The lead and dependent tasks receive this summary.|Teilen Sie nur freigegebene Informationen. Die Leitung und abhängige Aufgaben erhalten diese Zusammenfassung.|Chỉ chia sẻ thông tin đã duyệt. Tác nhân phụ trách và nhiệm vụ phụ thuộc sẽ nhận bản tóm tắt.
Shared outcome|Geteiltes Ergebnis|Kết quả được chia sẻ
Share and complete|Teilen und abschließen|Chia sẻ và hoàn thành
Assessment|Bewertung|Đánh giá
Open task|Aufgabe öffnen|Mở nhiệm vụ
New objective|Neues Ziel|Mục tiêu mới
Metric|Kennzahl|Chỉ số
Target count|Zielwert|Số lượng mục tiêu
Lead agent|Leitender Agent|Tác nhân phụ trách
Deadline (UTC)|Frist (UTC)|Hạn chót (UTC)
Allow supervised provider requests. Each send requires separate approval and may incur charges.|Beaufsichtigte Anfragen an Anbieter zulassen. Jede Übermittlung benötigt eine eigene Freigabe und kann Kosten verursachen.|Cho phép yêu cầu có giám sát đến nhà cung cấp. Mỗi lần gửi cần được duyệt riêng và có thể phát sinh chi phí.
Assignments|Zuweisungen|Phân công
Tasks complete|Erledigte Aufgaben|Nhiệm vụ đã hoàn thành
Remaining|Noch erforderlich|Còn lại
Days left|Verbleibende Tage|Số ngày còn lại
Needed per day|Pro Tag erforderlich|Cần mỗi ngày
Results by channel|Ergebnisse nach Kanal|Kết quả theo kênh
Record progress|Fortschritt erfassen|Ghi nhận tiến độ
Enter cumulative totals for this channel. A new entry replaces its earlier counts. Count each result once across all channels.|Geben Sie die Gesamtwerte für diesen Kanal ein. Neue Werte ersetzen die vorherigen. Zählen Sie jedes Ergebnis kanalübergreifend nur einmal.|Nhập tổng tích lũy của kênh này. Bản ghi mới thay thế số liệu trước đó. Chỉ tính mỗi kết quả một lần trên tất cả các kênh.
Channel|Kanal|Kênh
Verified total|Bestätigte Gesamtzahl|Tổng đã xác minh
Evidence reference|Belegverweis|Tham chiếu bằng chứng
Save progress|Fortschritt speichern|Lưu tiến độ
Open a task to review its run. Mark it complete to prepare dependent work.|Öffnen Sie eine Aufgabe, um den Durchlauf zu prüfen. Schließen Sie die Aufgabe ab, um abhängige Arbeiten vorzubereiten.|Mở nhiệm vụ để xem lượt chạy. Đánh dấu hoàn thành để chuẩn bị các nhiệm vụ phụ thuộc.
Prepare ready tasks|Startbereite Aufgaben vorbereiten|Chuẩn bị nhiệm vụ sẵn sàng
Cancel objective|Ziel abbrechen|Hủy mục tiêu
No objectives yet|Noch keine Ziele|Chưa có mục tiêu
changed|Geändert|Đã thay đổi
achieved|Erreicht|Đạt mục tiêu
expired|Abgelaufen|Hết hạn
objective-launch|Ziel gestartet|Đã bắt đầu mục tiêu
objective-update|Ziel aktualisiert|Đã cập nhật mục tiêu
The comparison is incomplete.|Der Vergleich ist unvollständig.|Việc đối chiếu chưa hoàn tất.
Write access or issue status has changed.|Schreibzugriff oder Ticketstatus hat sich geändert.|Quyền ghi hoặc trạng thái phiếu đã thay đổi.
The observations differ from the pinned target.|Die Angaben weichen vom festgelegten Ziel ab.|Thông tin quan sát được khác với đích đã ghim.
The pull request records conflict.|Die Angaben zum Pull Request widersprechen sich.|Thông tin về yêu cầu hợp nhất không khớp.
The project item records conflict.|Die Angaben zum Projekteintrag widersprechen sich.|Thông tin về mục dự án không khớp.
Check project privacy, edit access and the repository link.|Prüfen Sie die Sichtbarkeit des Projekts, die Bearbeitungsrechte und die Repository-Verknüpfung.|Hãy kiểm tra quyền riêng tư của dự án, quyền chỉnh sửa và liên kết kho mã.
The outcome of the reserved action is unconfirmed.|Das Ergebnis der vorgemerkten Aktion ist unbestätigt.|Kết quả của thao tác đã ghi nhận chưa được xác nhận.
The handoff history was restored from a backup.|Der Übergabeverlauf wurde aus einer Sicherung wiederhergestellt.|Lịch sử bàn giao đã được khôi phục từ bản sao lưu.
Publisher keys|Herausgeberschlüssel|Khóa nhà phát hành
After the first trust or revocation, every archive import in this workspace requires a signed release from a trusted key.|Nach der ersten Freigabe oder dem ersten Widerruf erfordert jeder Archivimport in diesem Arbeitsbereich eine Signatur mit einem vertrauenswürdigen Schlüssel.|Sau lần đầu tin cậy hoặc thu hồi khóa, mọi tệp lưu trữ nhập vào không gian này phải có chữ ký từ khóa được tin cậy.
Load publisher keys|Herausgeberschlüssel laden|Tải khóa nhà phát hành
Trusted publishers|Vertrauenswürdige Herausgeber|Nhà phát hành được tin cậy
Revoked fingerprints|Widerrufene Fingerabdrücke|Dấu vân tay đã thu hồi
This key was revoked in this workspace.|Dieser Schlüssel wurde in diesem Arbeitsbereich widerrufen.|Khóa này đã bị thu hồi trong không gian này.
Independently verify the publisher and retype the exact key fingerprint before trusting it.|Prüfen Sie den Herausgeber unabhängig und geben Sie vor der Freigabe den genauen Schlüsselfingerabdruck ein.|Xác minh nhà phát hành qua nguồn độc lập và nhập lại chính xác dấu vân tay của khóa trước khi tin cậy.
Confirm trusted fingerprint|Vertrauenswürdigen Fingerabdruck bestätigen|Xác nhận dấu vân tay đáng tin cậy
Trust publisher|Herausgeber vertrauen|Tin cậy nhà phát hành
Revoke a publisher key|Herausgeberschlüssel widerrufen|Thu hồi khóa nhà phát hành
Revocation permanently blocks this fingerprint here. Existing skill reviews and assignments remain active. Review them separately.|Der Widerruf sperrt diesen Fingerabdruck hier dauerhaft. Bisherige Freigaben und Zuweisungen bleiben aktiv. Prüfen Sie diese separat.|Việc thu hồi chặn vĩnh viễn dấu vân tay này tại đây. Các kỹ năng đã duyệt và phân công vẫn có hiệu lực. Hãy xem xét riêng.
Fingerprint to revoke|Zu widerrufender Fingerabdruck|Dấu vân tay cần thu hồi
Revoke key permanently|Schlüssel dauerhaft widerrufen|Thu hồi khóa vĩnh viễn
trust-publisher|Herausgeberschlüssel freigegeben|Đã tin cậy khóa nhà phát hành
revoke-publisher|Herausgeberschlüssel widerrufen|Đã thu hồi khóa nhà phát hành
Publisher verification failed. Check the archive, manifest and independently trusted public key.|Die Herausgeberprüfung ist fehlgeschlagen. Prüfen Sie das Archiv, das Manifest und den öffentlichen Schlüssel, dessen Vertrauenswürdigkeit Sie unabhängig bestätigt haben.|Không xác minh được nhà phát hành. Hãy kiểm tra tệp lưu trữ, tệp kê khai và khóa công khai đã được xác nhận là đáng tin cậy qua một nguồn độc lập.
Ctrl K|Strg K|Ctrl K
JSON|JSON-Vorlage|Mẫu JSON
Coordinator|Koordination|Điều phối viên
Executive assistant|Assistenz der Geschäftsführung|Trợ lý điều hành
Marketing assistant|Marketingassistenz|Trợ lý tiếp thị
Community researcher|Community-Analyse|Chuyên viên nghiên cứu cộng đồng
Social editor|Social-Media-Redaktion|Biên tập viên mạng xã hội
Search specialist|Suchmaschinenoptimierung|Chuyên viên tìm kiếm
Email editor|E-Mail-Redaktion|Biên tập viên email
Developer 1|Entwicklung 1|Lập trình viên 1
Developer 2|Entwicklung 2|Lập trình viên 2
Developer 3|Entwicklung 3|Lập trình viên 3
CEO|Geschäftsführung (CEO)|Giám đốc điều hành (CEO)
CTO|Technische Leitung (CTO)|Giám đốc công nghệ (CTO)
CPO|Produktleitung (CPO)|Giám đốc sản phẩm (CPO)
CMO|Marketingleitung (CMO)|Giám đốc tiếp thị (CMO)
ID|Kennung|Mã định danh
PR|Pull Request|Yêu cầu hợp nhất
High|Hoch|Cao
Demo|Demo|Bản thử
Demo local|Lokale Demo|Bản thử cục bộ
Demo CLI|CLI-Demo|Bản thử CLI
demo|Demo|Bản thử
demo-local|Lokale Demo|Bản thử cục bộ
demo-cli|CLI-Demo|Bản thử CLI
demo-timeout|Demo mit Zeitüberschreitung|Mô phỏng hết thời gian
demo-failure|Demo mit Fehler|Mô phỏng lỗi
demo-partial|Demo mit Teilantwort|Mô phỏng phản hồi một phần
demo-malformed|Demo mit Formatfehler|Mô phỏng lỗi định dạng
demo-tool|Demo mit gesperrtem Werkzeug|Mô phỏng công cụ bị chặn
wasm-v1|Lokales WebAssembly-Modul v1|Mô-đun WebAssembly cục bộ v1
native-v1|Lokales Windows-Modul v1|Mô-đun Windows cục bộ v1
Error reference|Fehlerreferenz|Mã tham chiếu lỗi
The desktop request failed.|Die Desktop-Anfrage ist fehlgeschlagen.|Yêu cầu đến ứng dụng máy tính đã thất bại.
Check the required fields and remove unexpected or duplicate fields.|Prüfen Sie die Pflichtfelder und entfernen Sie unerwartete oder doppelte Felder.|Kiểm tra các trường bắt buộc và xóa trường thừa hoặc trùng.
Expected a bounded JSON object with distinct string fields.|Ein größenbegrenztes JSON-Objekt mit eindeutigen Textfeldern wird erwartet.|Cần đối tượng JSON đúng giới hạn kích thước với các trường văn bản riêng biệt.
Select a valid workspace.|Wählen Sie einen gültigen Arbeitsbereich.|Chọn không gian làm việc hợp lệ.
This action is not supported on this connection.|Diese Verbindung unterstützt die Aktion nicht.|Kết nối này không hỗ trợ thao tác đó.
The requested record was not found. Refresh the workspace.|Eintrag nicht gefunden. Aktualisieren Sie den Arbeitsbereich.|Không tìm thấy bản ghi. Hãy tải lại không gian làm việc.
Access denied. Check the current permissions and membership.|Zugriff verweigert. Prüfen Sie die aktuellen Berechtigungen und die Mitgliedschaft.|Truy cập bị từ chối. Kiểm tra quyền hiện tại và tư cách thành viên.
The credential was rejected or is unavailable.|Anmeldedaten abgelehnt oder nicht verfügbar.|Thông tin xác thực bị từ chối hoặc không có sẵn.
Browser access is disabled.|Browserzugriff ist deaktiviert.|Đã tắt truy cập qua trình duyệt.
Use GET for the health check.|Verwenden Sie GET für die Statusprüfung.|Dùng GET để kiểm tra trạng thái.
The service is busy. Try again later.|Der Dienst ist ausgelastet. Versuchen Sie es später erneut.|Dịch vụ đang bận. Hãy thử lại sau.
Claim the task before continuing.|Übernehmen Sie zuerst die Aufgabe.|Nhận nhiệm vụ trước khi tiếp tục.
An active lease already exists.|Es gibt bereits eine aktive Reservierung.|Đã có quyền tạm giữ đang hiệu lực.
This lease has expired or been revoked.|Diese Reservierung ist abgelaufen oder wurde widerrufen.|Quyền tạm giữ đã hết hạn hoặc bị thu hồi.
The record changed. Refresh and review it again.|Der Eintrag hat sich geändert. Aktualisieren und prüfen Sie ihn erneut.|Bản ghi đã thay đổi. Hãy tải lại và kiểm tra.
This request conflicts with an existing record or reservation.|Diese Anfrage steht im Konflikt mit einem Eintrag oder einer Reservierung.|Yêu cầu xung đột với một bản ghi hoặc quyền tạm giữ hiện có.
Review the current content and confirm the exact action.|Prüfen Sie den aktuellen Inhalt und bestätigen Sie die genaue Aktion.|Kiểm tra nội dung hiện tại và xác nhận đúng thao tác.
The request exceeds a configured size or capacity limit.|Die Anfrage überschreitet eine Größen- oder Kapazitätsgrenze.|Yêu cầu vượt giới hạn kích thước hoặc dung lượng đã đặt.
The budget cannot accommodate this run. Check limits and reservations.|Das Budget reicht für diesen Lauf nicht aus. Prüfen Sie Grenzen und Reservierungen.|Ngân sách không đủ cho lượt chạy này. Kiểm tra hạn mức và khoản đã giữ.
The workspace is paused.|Der Arbeitsbereich ist pausiert.|Không gian làm việc đang tạm dừng.
Service offline or unreachable. Check state before retrying.|Dienst offline oder nicht erreichbar. Prüfen Sie vor einem erneuten Versuch den Status.|Dịch vụ ngoại tuyến hoặc không thể kết nối. Kiểm tra trạng thái trước khi thử lại.
Cannot read or save local data. Check the data directory.|Lokale Daten können nicht gelesen oder gespeichert werden. Prüfen Sie den Datenordner.|Không thể đọc hoặc lưu dữ liệu cục bộ. Kiểm tra thư mục dữ liệu.
Unexpected response. Inspect the current state before retrying.|Unerwartete Antwort. Prüfen Sie vor einem erneuten Versuch den aktuellen Status.|Phản hồi không như dự kiến. Kiểm tra trạng thái hiện tại trước khi thử lại.
The outcome is uncertain. Check existing evidence before retrying.|Das Ergebnis ist unklar. Prüfen Sie vor einem erneuten Versuch die vorhandenen Nachweise.|Chưa rõ kết quả. Kiểm tra bằng chứng hiện có trước khi thử lại.
Shortcut already in use|Tastenkürzel bereits vergeben|Phím tắt đã được sử dụng
The backup does not match this workspace or its reviewed data.|Die Sicherung passt nicht zum Arbeitsbereich oder zu den geprüften Daten.|Bản sao lưu không khớp với không gian này hoặc dữ liệu đã duyệt.
No local MCP profile. See docs/mcp.md|Kein lokales MCP-Profil. Siehe docs/mcp.md|Chưa có cấu hình MCP cục bộ. Xem docs/mcp.md
Check the pinned team certificate and device enrollment.|Prüfen Sie das hinterlegte Teamzertifikat und die Geräteregistrierung.|Kiểm tra chứng chỉ nhóm đã ghim và đăng ký thiết bị.
The action failed. Check its prerequisites and current state.|Aktion fehlgeschlagen. Prüfen Sie die Voraussetzungen und den aktuellen Status.|Thao tác thất bại. Kiểm tra điều kiện cần và trạng thái hiện tại.
History settings|Verlaufseinstellungen|Cài đặt lịch sử
These limits apply to visible history. The audit trail, runs, decisions and receipts remain.|Diese Grenzen gelten für den sichtbaren Verlauf. Prüfprotokoll, Läufe, Entscheidungen und Belege bleiben erhalten.|Giới hạn áp dụng cho lịch sử hiển thị. Nhật ký kiểm tra, lượt chạy, quyết định và biên nhận vẫn còn.
Days to show|Anzahl Tage|Số ngày hiển thị
Maximum entries|Maximale Einträge|Số mục tối đa
The export contains actor IDs, actions and timestamps. Keep it private.|Der Export enthält Akteur-IDs, Aktionen und Zeitstempel. Vertraulich aufbewahren.|Bản xuất chứa mã người thực hiện, thao tác và thời gian. Hãy lưu giữ riêng tư.
Export history|Verlauf exportieren|Xuất lịch sử
Clear visible history|Sichtbaren Verlauf leeren|Xóa lịch sử hiển thị
The clear event remains visible. Recover earlier events within the current limits at any time.|Der Löschvorgang bleibt sichtbar. Frühere Ereignisse lassen sich innerhalb der aktuellen Grenzen jederzeit wiederherstellen.|Thao tác xóa vẫn hiển thị. Có thể khôi phục các sự kiện trước đó trong giới hạn hiện tại bất cứ lúc nào.
Recover history|Verlauf wiederherstellen|Khôi phục lịch sử
Latest|Neueste|Mới nhất
Newer|Neuere|Mới hơn
Older|Ältere|Cũ hơn
Filters apply to this page.|Filter gelten für diese Seite.|Bộ lọc áp dụng cho trang này.
Archive for review (UTC)|Zur Prüfung archivieren (UTC)|Lưu trữ để xem xét (UTC)
Archive after days|Nach Tagen archivieren|Lưu trữ sau số ngày
From this save, 1–3650 days. Leave blank for no timer.|Ab dem Speichern, 1–3650 Tage. Leer lassen für unbegrenzt.|Từ lần lưu này, 1–3650 ngày. Để trống nếu không giới hạn.
Archive deadline|Archivierungstermin|Hạn lưu trữ
Keep credentials and customer records out of notes. Only active role and shared notes can enter a run.|Keine Zugangsdaten oder Kundendaten in Notizen speichern. Nur aktive Rollen- und gemeinsame Notizen gelangen in Läufe.|Không lưu thông tin đăng nhập hoặc hồ sơ khách hàng. Chỉ ghi chú đang hoạt động của vai trò và nhóm được dùng khi chạy.
Pin|Anheften|Ghim
Unpin|Lösen|Bỏ ghim
proposed|Vorgeschlagen|Đề xuất
Summary proposal|Zusammenfassung vorschlagen|Đề xuất bản tóm tắt
Review excerpts from up to eight active notes. No provider receives them.|Auszüge aus bis zu acht aktiven Notizen prüfen. Kein Anbieter erhält sie.|Xem trích đoạn từ tối đa tám ghi chú đang hoạt động. Không gửi cho nhà cung cấp.
Preview summary|Zusammenfassung anzeigen|Xem trước bản tóm tắt
Save proposal|Vorschlag speichern|Lưu đề xuất
New note ID|Neue Notiz-ID|Mã ghi chú mới
Export scope|Bereich exportieren|Xuất phạm vi
The file contains all current notes in this scope, including archived notes. Store it privately.|Die Datei enthält alle aktuellen Notizen dieses Bereichs einschließlich archivierter Notizen. Vertraulich aufbewahren.|Tệp chứa tất cả ghi chú hiện có trong phạm vi này, kể cả ghi chú đã lưu trữ. Hãy lưu giữ riêng tư.
Format|Format|Định dạng
Remove note|Notiz entfernen|Xóa ghi chú
Removal clears this note and its history. A private backup is created. Existing runs, copies and exports remain.|Die Notiz und ihr Verlauf werden entfernt. Eine private Sicherung wird erstellt. Frühere Läufe, Kopien und Exporte bleiben erhalten.|Xóa ghi chú và lịch sử của ghi chú, đồng thời tạo bản sao lưu riêng tư. Các lượt chạy, bản sao và bản xuất trước đây vẫn còn.
Type the note ID|Notiz-ID eingeben|Nhập mã ghi chú
No active notes in this scope|Keine aktiven Notizen in diesem Bereich|Không có ghi chú đang hoạt động trong phạm vi này
Local Git|Lokales Git|Git cục bộ
MCP echo|MCP-Echotest|Kiểm tra phản hồi MCP
Connections|Verbindungen|Kết nối
Configure Claude API and local providers · Ollama, LM Studio, llama.cpp, vLLM|Claude API und lokale Anbieter einrichten · Ollama, LM Studio, llama.cpp, vLLM|Thiết lập Claude API và nhà cung cấp cục bộ · Ollama, LM Studio, llama.cpp, vLLM
AI Providers|KI-Anbieter|Nhà cung cấp AI
Codex CLI · ChatGPT|Codex CLI · ChatGPT|Codex CLI · ChatGPT
Codex CLI / ChatGPT|Codex CLI / ChatGPT|Codex CLI / ChatGPT
OpenAI / Codex CLI / ChatGPT subscription|OpenAI / Codex CLI / ChatGPT-Abonnement|OpenAI / Codex CLI / Gói ChatGPT
remote|Entfernt|Từ xa
ChatGPT plan usage. Limits or credits may apply.|Nutzung des ChatGPT-Tarifs. Es können Limits gelten oder Guthaben verbraucht werden.|Sử dụng gói ChatGPT. Có thể áp dụng hạn mức hoặc dùng tín dụng.
Codex CLI with ChatGPT sign-in. Ephemeral read-only draft, no enabled agent tools. No API key fallback.|Codex CLI mit ChatGPT-Anmeldung. Temporärer Entwurf mit Lesezugriff ohne aktivierte Agentenwerkzeuge. Kein Ausweichen auf API-Schlüssel.|Codex CLI với đăng nhập ChatGPT. Bản nháp tạm thời chỉ đọc, không bật công cụ tác nhân. Không chuyển sang khóa API.
Windows Store Codex. Sign in with ChatGPT per workspace and approve each draft. Plan limits apply. No API keys.|Codex aus dem Windows Store. Melden Sie sich je Arbeitsbereich mit ChatGPT an und genehmigen Sie jeden Entwurf. Es gelten die Tariflimits. Keine API-Schlüssel.|Codex từ Windows Store. Đăng nhập ChatGPT riêng cho từng không gian làm việc và phê duyệt từng bản nháp. Áp dụng hạn mức gói. Không dùng khóa API.
Check the Codex installation and ChatGPT sign-in in AI Providers, then reconnect this agent.|Prüfen Sie unter KI-Anbieter die Codex-Installation und ChatGPT-Anmeldung und verbinden Sie den Agenten erneut.|Kiểm tra cài đặt Codex và đăng nhập ChatGPT trong Nhà cung cấp AI, rồi kết nối lại tác nhân.
Cancel active work and disable this agent's schedules before switching runtimes.|Brechen Sie laufende Arbeiten ab und deaktivieren Sie die Zeitpläne dieses Agenten, bevor Sie die Laufzeit wechseln.|Hủy công việc đang chạy và tắt lịch của tác nhân này trước khi đổi môi trường chạy.
Use the official local Codex CLI with ChatGPT sign-in. Agent Desk does not use API keys or API billing for this connection.|Verwenden Sie die offizielle lokale Codex CLI mit ChatGPT-Anmeldung. Agent Desk verwendet für diese Verbindung weder API-Schlüssel noch API-Abrechnung.|Dùng Codex CLI chính thức trên máy và đăng nhập bằng ChatGPT. Agent Desk không dùng khóa API hoặc tính phí API cho kết nối này.
Copy the command and run it in PowerShell to sign in with ChatGPT.|Kopieren Sie den Befehl und führen Sie ihn in PowerShell aus, um sich mit ChatGPT anzumelden.|Sao chép lệnh và chạy trong PowerShell để đăng nhập bằng ChatGPT.
Complete sign-in in your browser. Agent Desk will check automatically.|Schließen Sie die Anmeldung im Browser ab. Agent Desk prüft den Status automatisch.|Hoàn tất đăng nhập trong trình duyệt. Agent Desk sẽ tự động kiểm tra.
Sign out|Abmelden|Đăng xuất
Confirm sign out|Abmeldung bestätigen|Xác nhận đăng xuất
Stop checking|Prüfung beenden|Dừng kiểm tra
Sign out of ChatGPT for all agents in this workspace? Agent and model choices will be kept.|Für alle Agenten in diesem Arbeitsbereich von ChatGPT abmelden? Die Agenten- und Modellauswahl bleibt erhalten.|Đăng xuất ChatGPT cho mọi tác nhân trong không gian làm việc này? Các lựa chọn tác nhân và mô hình sẽ được giữ lại.
Copy sign-in command|Anmeldebefehl kopieren|Sao chép lệnh đăng nhập
Command copied|Befehl kopiert|Đã sao chép lệnh
Select the command above and copy it manually.|Markieren Sie den obigen Befehl und kopieren Sie ihn manuell.|Chọn lệnh ở trên và sao chép thủ công.
Not checked|Noch nicht geprüft|Chưa kiểm tra
Checking Codex…|Codex wird geprüft…|Đang kiểm tra Codex…
CLI unavailable|CLI nicht verfügbar|CLI không khả dụng
Signed in with ChatGPT|Mit ChatGPT angemeldet|Đã đăng nhập bằng ChatGPT
Sign-in required|Anmeldung erforderlich|Cần đăng nhập
Check Codex CLI|Codex CLI prüfen|Kiểm tra Codex CLI
Check again|Erneut prüfen|Kiểm tra lại
Checks the installed CLI and its sign-in status. No task is sent.|Prüft die installierte CLI und den Anmeldestatus. Es wird keine Aufgabe gesendet.|Kiểm tra CLI đã cài đặt và trạng thái đăng nhập. Không gửi nhiệm vụ nào.
The Microsoft Store version of Codex is required. Install it, then check again.|Die Microsoft Store-Version von Codex ist erforderlich. Installieren Sie diese und prüfen Sie erneut.|Cần phiên bản Codex từ Microsoft Store. Cài đặt rồi kiểm tra lại.
Sign in manually with PowerShell|Manuell mit PowerShell anmelden|Đăng nhập thủ công bằng PowerShell
Sign in with ChatGPT|Mit ChatGPT anmelden|Đăng nhập bằng ChatGPT
Opens Codex and your browser to sign in with ChatGPT.|Öffnet Codex und Ihren Browser für die Anmeldung mit ChatGPT.|Mở Codex và trình duyệt để đăng nhập bằng ChatGPT.
Codex model|Codex-Modell|Mô hình Codex
CLI default|CLI-Standard|Mặc định của CLI
Leave blank for the CLI default. Enter a model ID only, never an API key.|Leer lassen für den CLI-Standard. Geben Sie nur die Modell-ID ein, niemals einen API-Schlüssel.|Để trống để dùng mặc định của CLI. Chỉ nhập mã mô hình, tuyệt đối không nhập khóa API.
Start with a letter or digit. Only letters, digits, dots, underscores and hyphens are allowed.|Beginnen Sie mit einem Buchstaben oder einer Ziffer. Nur Buchstaben, Ziffern, Punkte, Unterstriche und Bindestriche sind erlaubt.|Bắt đầu bằng chữ cái hoặc chữ số. Chỉ dùng chữ cái, chữ số, dấu chấm, gạch dưới và gạch nối.
The executable has changed. Check the new path and hash before reconnecting.|Die Programmdatei hat sich geändert. Prüfen Sie vor der erneuten Verbindung den neuen Pfad und Hashwert.|Tệp thực thi đã thay đổi. Kiểm tra đường dẫn và mã băm mới trước khi kết nối lại.
Check your ChatGPT sign-in to enable connection.|Prüfen Sie Ihre ChatGPT-Anmeldung, um die Verbindung zu ermöglichen.|Kiểm tra trạng thái đăng nhập ChatGPT để kết nối.
Assign Codex to an agent|Codex einem Agenten zuweisen|Gán Codex cho tác nhân
Each send needs your approval and uses your ChatGPT plan limits. Scheduled runs are unavailable.|Jedes Senden muss genehmigt werden und zählt zum Nutzungslimit Ihres ChatGPT-Tarifs. Geplante Läufe sind nicht verfügbar.|Mỗi lần gửi cần được bạn phê duyệt và dùng hạn mức gói ChatGPT. Không hỗ trợ chạy theo lịch.
Codex agent|Codex-Agent|Tác nhân Codex
Choose an active agent|Aktiven Agenten auswählen|Chọn tác nhân đang hoạt động
Create or activate an agent in Agents first.|Erstellen oder aktivieren Sie zuerst unter Agenten einen Agenten.|Trước tiên, tạo hoặc kích hoạt một tác nhân trong mục Tác nhân.
Agents using Codex|Agenten mit Codex|Tác nhân dùng Codex
This cancels active work and returns the agent to Manual. You stay signed in to Codex CLI.|Bricht laufende Arbeiten ab und stellt den Agenten auf Manuell zurück. Sie bleiben bei Codex CLI angemeldet.|Hủy công việc đang chạy và đưa tác nhân về chế độ thủ công. Bạn vẫn đăng nhập Codex CLI.
After Run now, open the run in Activity to preview the request and approve one send.|Öffnen Sie nach „Jetzt starten“ den Lauf unter Aktivität, um die Anfrage zu prüfen und einmalig freizugeben.|Sau khi chọn Chạy ngay, mở lần chạy trong Hoạt động để xem trước yêu cầu và duyệt gửi một lần.
Local providers use Manual agents. For Codex CLI, open AI Providers.|Lokale Anbieter verwenden manuelle Agenten. Für Codex CLI öffnen Sie KI-Anbieter.|Nhà cung cấp cục bộ sử dụng tác nhân thủ công. Để dùng Codex CLI, mở Nhà cung cấp AI.
This check identifies the executable only. Set up Codex in AI Providers.|Diese Prüfung identifiziert lediglich die Programmdatei. Richten Sie Codex unter KI-Anbieter ein.|Thao tác kiểm tra này chỉ nhận diện tệp thực thi. Thiết lập Codex trong Nhà cung cấp AI.
Saving keeps your Codex connection. Change the model or reconnect in Settings → AI Providers.|Ihre Codex-Verbindung bleibt beim Speichern erhalten. Unter Einstellungen → KI-Anbieter können Sie das Modell ändern oder sich erneut verbinden.|Khi lưu, kết nối Codex được giữ nguyên. Đổi mô hình hoặc kết nối lại trong Cài đặt → Nhà cung cấp AI.
Saving keeps your Claude Code connection. Change the model or reconnect in Settings → AI Providers.|Ihre Claude-Code-Verbindung bleibt beim Speichern erhalten. Unter Einstellungen → KI-Anbieter können Sie das Modell ändern oder sich erneut verbinden.|Khi lưu, kết nối Claude Code được giữ nguyên. Đổi mô hình hoặc kết nối lại trong Cài đặt → Nhà cung cấp AI.
codex-login|Codex-Anmeldung|Đăng nhập Codex
This agent’s runtime changed. Reopen the agent before editing.|Die Laufzeit dieses Agenten hat sich geändert. Öffnen Sie ihn vor dem Bearbeiten erneut.|Môi trường chạy của tác nhân đã thay đổi. Mở lại tác nhân trước khi chỉnh sửa.
Run now prepares a request. Open it in Activity to review and send once with Codex. ChatGPT plan limits apply.|„Jetzt starten“ bereitet eine Anfrage vor. Prüfen Sie sie unter Aktivität und senden Sie sie einmalig mit Codex. Die Limits Ihres ChatGPT-Tarifs gelten.|Chạy ngay sẽ chuẩn bị yêu cầu. Mở trong Hoạt động để kiểm tra và gửi một lần bằng Codex. Áp dụng hạn mức gói ChatGPT.
Open the run in Activity to review the Codex request.|Öffnen Sie den Lauf unter Aktivität, um die Codex-Anfrage zu prüfen.|Mở lần chạy trong Hoạt động để kiểm tra yêu cầu Codex.
Awaiting send approval|Wartet auf Sendefreigabe|Chờ duyệt gửi
ChatGPT plan limits apply|Limits des ChatGPT-Tarifs gelten|Áp dụng hạn mức gói ChatGPT
Review Codex request|Codex-Anfrage prüfen|Kiểm tra yêu cầu Codex
Preview the exact input before sending it to Codex through your ChatGPT account.|Prüfen Sie die genaue Eingabe vor dem Versand an Codex über Ihr ChatGPT-Konto.|Xem trước chính xác nội dung trước khi gửi đến Codex qua tài khoản ChatGPT của bạn.
Preview Codex request|Vorschau der Codex-Anfrage|Xem trước yêu cầu Codex
Processing|Verarbeitung|Xử lý
Isolation|Isolation|Cách ly
Usage|Nutzung|Mức sử dụng
AI usage and costs|KI-Nutzung und Kosten|Mức sử dụng và chi phí AI
Show report|Bericht anzeigen|Hiện báo cáo
Hide report|Bericht ausblenden|Ẩn báo cáo
Period (UTC)|Zeitraum (UTC)|Khoảng thời gian (UTC)
Last 7 days|Letzte 7 Tage|7 ngày qua
Last 30 days|Letzte 30 Tage|30 ngày qua
Last 90 days|Letzte 90 Tage|90 ngày qua
All time|Gesamter Zeitraum|Toàn bộ thời gian
Group by|Gruppieren nach|Nhóm theo
Provider|Anbieter|Nhà cung cấp
Day|Tag|Ngày
Week|Woche|Tuần
Month|Monat|Tháng
Refresh report|Bericht aktualisieren|Làm mới báo cáo
No provider requests in this period.|Keine Anfragen an Anbieter in diesem Zeitraum.|Không có yêu cầu nào đến nhà cung cấp trong khoảng thời gian này.
Requests|Anfragen|Yêu cầu
Reported tokens|Gemeldete Token|Token đã báo cáo
Estimated API cost (USD)|Geschätzte API-Kosten (USD)|Chi phí API ước tính (USD)
Priced requests|Anfragen mit Kostenschätzung|Yêu cầu có ước tính chi phí
Only supported Claude API requests with complete counts are priced. Confirmed charges appear under Spending limits.|Nur unterstützte Claude-API-Anfragen mit vollständigen Zählerständen erhalten eine Kostenschätzung. Bestätigte Kosten stehen unter Ausgabenlimits.|Chỉ ước tính chi phí cho các yêu cầu Claude API được hỗ trợ có đủ số liệu. Xem phí đã xác nhận trong giới hạn chi tiêu.
Requests with missing counts|Anfragen mit fehlenden Zählerständen|Yêu cầu thiếu số liệu
Group|Gruppe|Nhóm
Cache writes|In den Cache geschriebene Token|Token ghi vào bộ nhớ đệm
Cache reads|Aus dem Cache gelesene Token|Token đọc từ bộ nhớ đệm
Additional groups included in totals|Weitere Gruppen in den Summen|Nhóm khác đã tính vào tổng
Sending shares this input with Codex for one draft. No agent tools are granted. Review the result separately.|Beim Senden erhält Codex diese Eingabe für einen Entwurf. Es werden keine Agentenwerkzeuge freigegeben. Prüfen Sie das Ergebnis separat.|Khi gửi, Codex nhận nội dung này để tạo một bản nháp. Không cấp công cụ cho tác nhân. Kiểm tra kết quả riêng.
Codex is not connected. Reconnect in Settings → AI Providers and prepare a new run.|Codex ist nicht verbunden. Stellen Sie die Verbindung unter Einstellungen → KI-Anbieter wieder her und bereiten Sie einen neuen Lauf vor.|Codex chưa kết nối. Kết nối lại trong Cài đặt → Nhà cung cấp AI và chuẩn bị lần chạy mới.
Resume this workspace before sending a Codex request.|Setzen Sie den Arbeitsbereich fort, bevor Sie eine Codex-Anfrage senden.|Tiếp tục hoạt động của không gian làm việc trước khi gửi yêu cầu Codex.
A spending limit blocks Codex because ChatGPT credits may be used and the cost is unknown.|Ein Ausgabenlimit blockiert Codex, da ChatGPT-Guthaben verbraucht werden kann und die Kosten unbekannt sind.|Hạn mức chi tiêu chặn Codex vì có thể dùng tín dụng ChatGPT và chưa xác định được chi phí.
codex-connect|Codex verbinden|Kết nối Codex
codex-status|Codex-Status|Trạng thái Codex
Choose a provider|Anbieter auswählen|Chọn nhà cung cấp
Provider fee|Anbietergebühr|Phí nhà cung cấp
No provider fee|Keine Anbietergebühr|Không mất phí nhà cung cấp
Recorded cost|Erfasste Kosten|Chi phí đã ghi nhận
Tokens|Token|Token
Input tokens|Eingabetoken|Token đầu vào
Output tokens|Ausgabetoken|Token đầu ra
Model|Modell|Mô hình
Path|Pfad|Đường dẫn
Models found|Gefundene Modelle|Mô hình tìm thấy
Review connection|Verbindung prüfen|Xem lại kết nối
Supervised drafting|Beaufsichtigter Entwurf|Soạn thảo có giám sát
Executable SHA-256|SHA-256 der Programmdatei|SHA-256 của tệp thực thi
Required filename|Erforderlicher Dateiname|Tên tệp bắt buộc
Pin the SHA-256 of a reviewed Windows stdio v1 executable. Place the file in the data folder under Diagnostics.|SHA-256 der geprüften Windows-Programmdatei für stdio v1 hinterlegen. Legen Sie die Datei im unter Diagnose angegebenen Datenordner ab.|Ghim mã SHA-256 của tệp thực thi Windows stdio v1 đã duyệt. Đặt tệp vào thư mục dữ liệu nêu ở mục Chẩn đoán.
No network capabilities or child processes. Windows resources and private package storage may be available.|Keine Netzwerkberechtigung oder Unterprozesse. Windows-Ressourcen und privater Paketspeicher können zugänglich sein.|Không cấp quyền mạng hay tiến trình con. Có thể truy cập tài nguyên Windows và bộ nhớ riêng của gói.
Supervised runs only. Charges are unknown. See docs/native.md.|Nur beaufsichtigte Läufe. Kosten unbekannt. Siehe docs/native.md.|Chỉ chạy dưới sự giám sát. Chưa rõ chi phí. Xem docs/native.md.
Run once or approve one scheduled start.|Einmal ausführen oder einen geplanten Start genehmigen.|Chạy một lần hoặc duyệt một lượt theo lịch.
Create or activate a Manual agent to connect a provider.|Erstellen oder aktivieren Sie einen Agenten mit manueller Laufzeit, um einen Anbieter zu verbinden.|Tạo hoặc kích hoạt tác nhân thủ công để kết nối nhà cung cấp.
Listing contacts only the selected service. Select or enter a model ID.|Die Abfrage kontaktiert nur den ausgewählten Dienst. Modell-ID auswählen oder eingeben.|Chỉ truy vấn dịch vụ đã chọn. Chọn hoặc nhập mã mô hình.
Enter exactly 64 lowercase hexadecimal characters.|Genau 64 Hexadezimalzeichen in Kleinbuchstaben eingeben.|Nhập đúng 64 ký tự thập lục phân viết thường.
Enter the model ID only. Never enter an API key.|Nur die Modell-ID eingeben, niemals einen API-Schlüssel.|Chỉ nhập mã mô hình. Không nhập khóa API.
Invalid SHA-256. Check the digest before saving.|Ungültiger SHA-256-Wert. Vor dem Speichern prüfen.|Mã SHA-256 không hợp lệ. Kiểm tra mã trước khi lưu.
Saving replaces this agent’s connection and clears its scheduled module grants.|Speichern ersetzt die Verbindung dieses Agenten und entfernt seine Freigaben für geplante Modulstarts.|Khi lưu, kết nối của tác nhân sẽ được thay thế và quyền chạy mô-đun theo lịch bị xóa.
Saving does not start a provider. Review each run separately.|Beim Speichern wird kein Anbieter gestartet. Prüfen Sie jeden Lauf einzeln.|Lưu không khởi chạy nhà cung cấp. Duyệt riêng từng lượt chạy.
Disconnecting cancels active supervised work and removes scheduled module grants.|Trennen beendet laufende beaufsichtigte Arbeiten und entfernt geplante Modulfreigaben.|Ngắt kết nối sẽ hủy công việc đang được giám sát và xóa quyền chạy mô-đun theo lịch.
Checks the selected executable. Vendor CLI jobs still require manual handoff.|Prüft die gewählte Programmdatei. CLI-Aufträge von Anbietern erfordern weiterhin eine manuelle Übergabe.|Kiểm tra tệp thực thi đã chọn. Công việc CLI của nhà cung cấp vẫn cần bàn giao thủ công.
Preview expired. Review the current input again.|Vorschau abgelaufen. Aktuelle Eingabe erneut prüfen.|Bản xem trước hết hạn. Duyệt lại dữ liệu đầu vào.
Run the pinned executable once. No network capabilities or child processes. Windows resources and private package storage may be available.|Geprüfte Datei einmal ausführen. Keine Netzwerkberechtigung oder Unterprozesse. Windows-Ressourcen und privater Paketspeicher können zugänglich sein.|Chạy tệp đã ghim một lần. Không cấp quyền mạng hay tiến trình con. Có thể truy cập tài nguyên Windows và bộ nhớ riêng của gói.
The module cannot access files, the network, processes or environment variables.|Das Modul kann nicht auf Dateien, Netzwerk, Prozesse oder Umgebungsvariablen zugreifen.|Mô-đun không thể truy cập tệp, mạng, tiến trình hoặc biến môi trường.
A spending limit blocks this unpriced provider.|Ein Ausgabenlimit sperrt diesen Anbieter mit unbekannten Kosten.|Hạn mức chi tiêu chặn nhà cung cấp chưa rõ giá này.
Received bytes|Empfangene Bytes|Số byte đã nhận
supervised|Beaufsichtigt|Có giám sát
supervising|In Bearbeitung|Đang giám sát
interrupted|Unterbrochen|Đã gián đoạn
Action|Aktion|Hành động
Actor|Ausgeführt von|Người thực hiện
Correlation ID|Korrelations-ID|Mã đối chiếu
Plan invalidated or retry limit reached|Plan nicht mehr gültig oder maximale Anzahl an Versuchen erreicht.|Kế hoạch không còn hiệu lực hoặc đã hết lượt thử lại.
provider_failed|Anbieterfehler|Nhà cung cấp gặp lỗi
timeout|Zeitüberschreitung|Đã hết thời gian chờ
incomplete_stream|Unvollständiger Datenstrom|Luồng dữ liệu không đầy đủ
invalid_response|Ungültige Antwort|Phản hồi không hợp lệ
tool_forbidden|Werkzeugzugriff verweigert|Không được phép dùng công cụ
runtime_unavailable|Laufzeit nicht verfügbar|Môi trường chạy không khả dụng
invalid_draft|Ungültiger Entwurf|Bản nháp không hợp lệ
interrupted locally|Lokal unterbrochen|Đã gián đoạn trên thiết bị
expired context|Kontext abgelaufen|Ngữ cảnh đã hết hạn
provider interrupted|Anfrage beim Anbieter unterbrochen|Yêu cầu đến nhà cung cấp bị gián đoạn
restricted host stopped|Isolierte Laufzeit gestoppt|Môi trường chạy cách ly đã dừng
invalid session|Ungültige Sitzung|Phiên không hợp lệ
deadline|Zeitlimit erreicht|Đã hết thời gian chạy
metering|Verbrauchsmessung fehlgeschlagen|Không đo được mức sử dụng
guest initialization refused|Modulinitialisierung verweigert|Từ chối khởi tạo mô-đun
missing guest memory|Modulspeicher fehlt|Thiếu bộ nhớ mô-đun
input bounds|Eingabe außerhalb des Speicherbereichs|Dữ liệu đầu vào vượt vùng nhớ
output bounds|Ausgabe außerhalb des Speicherbereichs|Dữ liệu đầu ra vượt vùng nhớ
unsupported draft ABI|Nicht unterstützte Entwurfsschnittstelle|Giao diện tạo bản nháp không được hỗ trợ
guest trapped|Modul mit Fehler abgebrochen|Mô-đun đã dừng do lỗi
output encoding|Ungültige Ausgabekodierung|Mã hóa đầu ra không hợp lệ
execution limit|Ausführungslimit erreicht|Đã đạt giới hạn thực thi
guest refused or invalid draft length|Modul hat abgelehnt oder der Entwurf hat eine ungültige Länge|Mô-đun từ chối hoặc độ dài bản nháp không hợp lệ
provider unavailable|Anbieter nicht verfügbar|Nhà cung cấp không khả dụng
provider exited|Anbieterprozess beendet|Tiến trình nhà cung cấp đã thoát
executable_mismatch|Programmdatei stimmt nicht mit der freigegebenen Version überein|Tệp thực thi khác với phiên bản đã duyệt
executable size|Ungültige Größe der Programmdatei|Kích thước tệp thực thi không hợp lệ
missing output|Ausgabe fehlt|Thiếu dữ liệu đầu ra
invalid_output|Ungültige Ausgabe|Dữ liệu đầu ra không hợp lệ
output_limit|Ausgabelimit erreicht|Đã đạt giới hạn đầu ra
version|Nicht unterstützte Protokollversion|Phiên bản giao thức không được hỗ trợ
input delivery|Eingabe konnte nicht übermittelt werden|Không gửi được dữ liệu đầu vào
process wait|Warten auf Prozess fehlgeschlagen|Không thể chờ tiến trình
resume refused|Prozessfortsetzung verweigert|Không được phép tiếp tục tiến trình
isolated launch|Isolierter Start fehlgeschlagen|Không khởi chạy được tiến trình cách ly
job unavailable|Windows-Auftragsobjekt nicht verfügbar|Đối tượng tác vụ Windows không khả dụng
job limits|Prozesslimits konnten nicht gesetzt werden|Không đặt được giới hạn tiến trình
stage cleanup|Bereinigung der temporären Dateien fehlgeschlagen|Không dọn được tệp tạm
provider root|Anbieterverzeichnis fehlt|Thiếu thư mục nhà cung cấp
native journal|Wiederherstellungsprotokoll nicht verfügbar|Nhật ký khôi phục không khả dụng
profile journal|Profil konnte nicht protokolliert werden|Không ghi được nhật ký hồ sơ
profile collision journal|Profilkonflikt konnte nicht protokolliert werden|Không ghi được xung đột hồ sơ
existing package refused|Vorhandenes Paket abgelehnt|Từ chối gói đã tồn tại
package sid|Ungültige Paketsicherheitskennung|Mã bảo mật của gói không hợp lệ
package encoding|Paketkennung konnte nicht kodiert werden|Không mã hóa được mã gói
package ACL|Paketzugriffsrechte nicht verfügbar|Không đọc được quyền truy cập gói
restrict file|Dateizugriff konnte nicht eingeschränkt werden|Không giới hạn được quyền truy cập tệp
open token|Zugriffstoken konnte nicht geöffnet werden|Không mở được mã thông báo truy cập
isolation token|Isolierung konnte nicht bestätigt werden|Không xác minh được trạng thái cách ly
LPAC required|Windows-LPAC erforderlich|Cần Windows LPAC
access descriptor|Zugriffsbedingungen konnten nicht gelesen werden|Không đọc được điều kiện truy cập
isolation check|Isolierungsprüfung fehlgeschlagen|Kiểm tra cách ly thất bại
package access check failed|Prüfung des Paketzugriffs fehlgeschlagen|Không kiểm tra được quyền truy cập gói
capability token|Prozessberechtigungen konnten nicht geprüft werden|Không kiểm tra được quyền của tiến trình
package mismatch|Paket stimmt nicht überein|Gói không khớp
unexpected capabilities|Unerwartete Prozessberechtigungen|Tiến trình có quyền ngoài dự kiến
staging|Bereitstellung fehlgeschlagen|Không chuẩn bị được tệp chạy
stage|Ungültiger temporärer Pfad|Đường dẫn tạm không hợp lệ
copy|Kopieren fehlgeschlagen|Không sao chép được tệp
pin lock|Programmdatei konnte nicht gesperrt werden|Không khóa được tệp thực thi
hash|Prüfsumme konnte nicht berechnet werden|Không tính được mã kiểm tra
stdin|Standardeingabe nicht verfügbar|Đầu vào chuẩn không khả dụng
stdout|Standardausgabe nicht verfügbar|Đầu ra chuẩn không khả dụng
pipe inheritance|Übertragung der Datenkanäle fehlgeschlagen|Không chuyển được kênh dữ liệu
attribute list|Prozessattribute konnten nicht initialisiert werden|Không khởi tạo được thuộc tính tiến trình
process attribute|Prozessattribut konnte nicht gesetzt werden|Không đặt được thuộc tính tiến trình
system root|Windows-Systemverzeichnis fehlt|Thiếu thư mục hệ thống Windows
needs reconciliation|Abgleich erforderlich|Cần đối chiếu
retry wait|Warten auf Wiederholung|Chờ thử lại
no external effects|Keine externen Auswirkungen|Không có tác động bên ngoài
local / WebAssembly draft v1 / no host imports|Lokal / WebAssembly-Entwurf v1 / keine Hostimporte|Cục bộ / bản nháp WebAssembly v1 / không nhập chức năng máy chủ
local / Windows LPAC / pinned stdio v1|Lokal / Windows LPAC / festgelegtes stdio v1|Cục bộ / Windows LPAC / stdio v1 đã ghim
Manual agent only. Confirm each send. Processing location unknown.|Nur manuelle Agenten. Jeden Versand bestätigen. Verarbeitungsort unbekannt.|Chỉ dành cho tác nhân thủ công. Xác nhận từng lần gửi. Chưa rõ nơi xử lý.
Restricted local module|Eingeschränktes lokales Modul|Mô-đun cục bộ giới hạn
Manual agent only. Digest pinned. No filesystem, network, tools or processes.|Nur manuelle Agenten. Prüfsumme festgelegt. Kein Zugriff auf Dateisystem, Netzwerk, Werkzeuge oder Prozesse.|Chỉ dành cho tác nhân thủ công. Đã ghim mã kiểm tra. Không truy cập tệp, mạng, công cụ hay tiến trình.
Administrator-provisioned binary. Windows LPAC required. Confirm each run.|Programmdatei vom Betreiber bereitgestellt. Windows LPAC erforderlich. Jeden Lauf bestätigen.|Tệp nhị phân do quản trị viên cung cấp. Cần Windows LPAC. Xác nhận từng lần chạy.
invalid time|Ungültige Systemzeit. Prüfen Sie Datum und Uhrzeit.|Thời gian hệ thống không hợp lệ. Hãy kiểm tra ngày và giờ.
Reservations paused|Budgetreservierungen pausiert|Tạm dừng giữ tiền
Spending alert|Kostenwarnung|Cảnh báo chi tiêu
Recorded charge exceeds the reservation|Erfasste Kosten übersteigen die Reservierung|Chi phí đã ghi vượt số tiền đã giữ
Confirmed charges|Bestätigte Kosten|Chi phí đã xác nhận
Reserved|Reserviert|Số tiền đã giữ
Unresolved charges|Ungeklärte Kostenposten|Số khoản phí chưa xác minh
Total spent|Gesamtausgaben|Tổng đã chi
Available|Verfügbar|Còn lại
The ledger records charges separately from the monthly run count.|Die Kosten werden getrennt von der monatlichen Anzahl der Läufe erfasst.|Sổ chi phí ghi các khoản phí riêng biệt với số lượt chạy hằng tháng.
Not configured|Nicht eingerichtet|Chưa cấu hình
Budget scope|Budgetbereich|Phạm vi ngân sách
This agent uses the workspace limits.|Für diesen Agenten gelten die Arbeitsbereichslimits.|Tác nhân dùng hạn mức của không gian.
Edit limits|Limits bearbeiten|Sửa hạn mức
Set limits|Limits festlegen|Đặt hạn mức
Use cents for EUR and USD, pence for GBP and whole đồng for VND. The currency cannot be changed later.|Beträge in Cent für EUR und USD, Pence für GBP und ganzen Đồng für VND. Die Währung kann später nicht geändert werden.|Nhập cent cho EUR và USD, penny cho GBP và số đồng nguyên cho VND. Không thể thay đổi tiền tệ sau này.
Alert threshold|Warnschwelle|Ngưỡng cảnh báo
Jump to settings|Zu Einstellungen springen|Chuyển tới cài đặt
Device|Gerät|Thiết bị
Access and limits|Zugriff und Limits|Quyền và hạn mức
Data and recovery|Daten und Wiederherstellung|Dữ liệu và khôi phục
Data folder|Datenordner|Thư mục dữ liệu
Version|Version|Phiên bản
Run limit|Ausführungslimit|Giới hạn lượt chạy
Increase run limit|Ausführungslimit erhöhen|Tăng giới hạn lượt chạy
New total run limit|Neues Gesamtlimit für Ausführungen|Tổng giới hạn lượt chạy mới
Previous runs still count. Stopped agents need a new authorization.|Bisherige Ausführungen zählen weiter. Gestoppte Agenten benötigen eine neue Freigabe.|Các lượt chạy trước vẫn được tính. Tác nhân đã dừng cần được cấp quyền lại.
Review limit|Limit prüfen|Xem lại giới hạn
Only Manual agents can use supervised drafting. No automatic sends.|Nur manuelle Agenten können beaufsichtigte Entwürfe nutzen. Kein automatischer Versand.|Chỉ tác nhân thủ công có thể soạn thảo có giám sát. Không tự động gửi.
Module SHA-256|Modul-SHA-256|SHA-256 của mô-đun
Pin the reviewed module’s lowercase SHA-256. Select its .wasm file for each authorization. No filesystem, network or tool access.|Den geprüften SHA-256-Wert des Moduls in Kleinbuchstaben festlegen. Bei jeder Freigabe die .wasm-Datei auswählen. Kein Zugriff auf Dateien, Netzwerk oder Werkzeuge.|Ghim mã SHA-256 viết thường của mô-đun đã duyệt. Chọn tệp .wasm mỗi lần cấp quyền. Không truy cập tệp, mạng hoặc công cụ.
Restricted local module · WebAssembly v1|Eingeschränktes lokales Modul · WebAssembly v1|Mô-đun cục bộ giới hạn · WebAssembly v1
Reviewed .wasm module · 60 KiB maximum|Geprüftes .wasm-Modul · maximal 60 KiB|Mô-đun .wasm đã duyệt · tối đa 60 KiB
Choose a module of 1–61440 bytes|Modul mit 1–61440 Bytes wählen|Chọn mô-đun từ 1 đến 61440 byte
Module differs from the approved SHA-256|Modul entspricht nicht dem geprüften SHA-256-Wert|Mô-đun khác với mã SHA-256 đã duyệt
Run once locally|Einmal lokal ausführen|Chạy cục bộ một lần
One-time scheduled modules|Einmalige Modulfreigaben für Zeitpläne|Mô-đun theo lịch một lần
local-slot-grant|Einmaliger Modulstart genehmigt|Đã cấp quyền chạy mô-đun một lần
local-slot-revoke|Modulfreigabe widerrufen|Đã thu hồi quyền chạy mô-đun
local-slot-consumed|Modulfreigabe verwendet|Đã dùng quyền chạy mô-đun
local-slot-blocked|Modulstart gesperrt|Đã chặn chạy mô-đun
choose a future slot within seven days|Wählen Sie einen Start innerhalb der nächsten sieben Tage.|Chọn lượt chạy trong vòng bảy ngày tới.
stale or unconfirmed grant|Freigabe veraltet oder nicht bestätigt.|Quyền đã cũ hoặc chưa được xác nhận.
eight local grants already stored|Bereits acht lokale Freigaben gespeichert.|Đã lưu tám quyền cục bộ.
Enable a schedule with an explicit task for a Manual agent connected to a restricted local module.|Aktivieren Sie einen Zeitplan mit einer konkreten Aufgabe für einen manuellen Agenten mit eingeschränktem lokalem Modul.|Bật lịch có nhiệm vụ cụ thể cho tác nhân thủ công đã kết nối mô-đun cục bộ giới hạn.
Authorized once|Einmalig genehmigt|Đã cấp quyền một lần
Preview next start|Nächsten Start prüfen|Xem trước lượt chạy kế tiếp
Exact plan|Vollständiger Plan|Kế hoạch chính xác
Preview expired. Preview the next start again.|Vorschau abgelaufen. Nächsten Start erneut prüfen.|Bản xem trước hết hạn. Xem lại lượt chạy kế tiếp.
Schedule or connection changed. Refresh before approving.|Zeitplan oder Verbindung geändert. Vor Freigabe aktualisieren.|Lịch hoặc kết nối đã thay đổi. Tải lại trước khi duyệt.
The approved module can run unattended once at this time. Later starts require a new grant.|Das genehmigte Modul darf zu diesem Zeitpunkt einmal unbeaufsichtigt laufen. Spätere Starts erfordern eine neue Freigabe.|Mô-đun được duyệt có thể chạy tự động một lần vào thời điểm này. Các lượt tiếp theo cần cấp quyền mới.
Allow next start only|Nur nächsten Start genehmigen|Chỉ cho phép lượt chạy kế tiếp
A local service may relay requests remotely. Processing location and billing are unknown.|Ein lokaler Dienst kann Anfragen weiterleiten. Verarbeitungsort und Kosten sind unbekannt.|Dịch vụ cục bộ có thể chuyển yêu cầu ra ngoài. Chưa rõ nơi xử lý và chi phí.
List models|Modelle anzeigen|Liệt kê mô hình
Disconnect|Trennen|Ngắt kết nối
Identify CLI executable|CLI-Datei prüfen|Kiểm tra tệp CLI
Send once|Einmal senden|Gửi một lần
Spending limits|Ausgabenlimits|Hạn mức chi tiêu
Integer minor units. A configured limit blocks unpriced model calls.|Geben Sie ganze Zahlen in der kleinsten Währungseinheit ein. Ein festgelegtes Limit sperrt Modellaufrufe mit unbekannten Kosten.|Nhập số nguyên theo đơn vị tiền tệ nhỏ nhất. Khi đặt hạn mức, ứng dụng sẽ chặn các lượt gọi mô hình chưa rõ chi phí.
Currency|Währung|Tiền tệ
Monthly|Monatlich|Hàng tháng
Per run|Pro Ausführung|Mỗi lần chạy
Package details|Paketdetails|Chi tiết gói
Unencrypted. Includes scripts and assets.|Unverschlüsselt. Skripte und Dateien eingeschlossen.|Không mã hóa. Bao gồm tập lệnh và tài nguyên.
Destination folder|Zielordner|Thư mục đích
Unsupported tool requirement|Nicht unterstütztes Werkzeug erforderlich|Cần công cụ chưa được hỗ trợ
Discover skills|Skills suchen|Tìm kỹ năng
Skills directory|Skill-Verzeichnis|Thư mục kỹ năng
Commit ID|Commit-ID|Mã commit
Skill path in repository|Skill-Pfad im Repository|Đường dẫn kỹ năng trong kho
Workflow map|Ablaufdiagramm|Sơ đồ quy trình
Retry history|Wiederholungsversuche|Lịch sử thử lại
Select earlier steps to wait for them. Clear all dependencies to start in parallel.|Wählen Sie Vorgänger aus, auf die der Schritt warten soll. Ohne Vorgänger kann er parallel starten.|Chọn các bước trước mà bước này cần chờ. Bỏ chọn tất cả để bắt đầu song song.
Workflow|Ablauf|Quy trình
Demo failure|Demo-Fehler|Lỗi mẫu
Demo timeout|Demo-Zeitüberschreitung|Hết thời gian mẫu
Demo partial|Demo-Teilantwort|Phản hồi mẫu một phần
Demo malformed|Demo-Formatfehler|Lỗi định dạng mẫu
Demo tool|Demo-Werkzeug|Công cụ mẫu
Manual|Manuell|Thủ công
Started|Gestartet|Bắt đầu
Attempt|Versuch|Lần thử
Duration|Dauer|Thời lượng
Tool access|Werkzeugzugriff|Quyền dùng công cụ
No tools|Keine Werkzeuge|Không có công cụ
Demo only|Nur Demo|Chỉ mô phỏng
This handoff is manual. Check the destination before sharing.|Manuelle Übergabe. Prüfen Sie vor der Weitergabe das Ziel.|Bàn giao thủ công. Kiểm tra nơi nhận trước khi chia sẻ.
Permissions|Berechtigungen|Quyền hạn
Approval mode|Freigabemodus|Chế độ phê duyệt
Change mode|Modus ändern|Đổi chế độ
current|aktuell|hiện tại
Plan|Plan|Kế hoạch
Auto|Automatisch|Tự động
Ask before each start, send and draft approval.|Vor jedem Start, jedem Senden und jeder Entwurfsfreigabe nachfragen.|Hỏi trước mỗi lần chạy, mỗi lần gửi và mỗi lần duyệt bản nháp.
Review the plan once. The request is then sent without another click. You still approve the draft.|Prüfen Sie den Plan einmal. Die Anfrage wird danach ohne weiteren Klick gesendet. Den Entwurf geben Sie weiterhin selbst frei.|Xem kế hoạch một lần. Sau đó yêu cầu được gửi mà không cần bấm thêm. Bạn vẫn tự duyệt bản nháp.
Start, send and approve drafts without asking. Limits and restrictions still apply.|Starten, senden und Entwürfe freigeben, ohne nachzufragen. Limits und Einschränkungen gelten weiterhin.|Chạy, gửi và duyệt bản nháp mà không hỏi. Giới hạn và hạn chế vẫn được áp dụng.
Applies to runs you start from now on. Publishing, external writes, skill and provider trust and workflow gates always ask.|Gilt für Läufe, die Sie ab jetzt starten. Veröffentlichungen, externe Schreibzugriffe, das Vertrauen in Skills und Anbieter sowie Workflow-Freigaben erfordern immer Ihre Bestätigung.|Áp dụng cho các lượt chạy bạn bắt đầu từ bây giờ. Việc xuất bản, ghi ra bên ngoài, tin cậy kỹ năng và nhà cung cấp, cùng các cổng duyệt quy trình luôn cần bạn xác nhận.
Approval mode sends this request to the connected provider when you choose Run now. Plan limits or charges may apply.|Im aktuellen Freigabemodus wird diese Anfrage mit „Jetzt starten“ an den verbundenen Anbieter gesendet. Es können Tariflimits oder Kosten anfallen.|Với chế độ phê duyệt hiện tại, yêu cầu này được gửi đến nhà cung cấp đã kết nối khi bạn chọn Chạy ngay. Có thể áp dụng giới hạn gói hoặc phí.
Request sent. The draft will appear in Activity.|Anfrage gesendet. Der Entwurf erscheint unter Aktivität.|Đã gửi yêu cầu. Bản nháp sẽ xuất hiện trong Hoạt động.
approval-mode|Freigabemodus geändert|Đã đổi chế độ phê duyệt
approval-mode-sent|Vom Freigabemodus gesendet|Đã gửi theo chế độ phê duyệt
approval-mode-approved|Vom Freigabemodus freigegeben|Đã duyệt theo chế độ phê duyệt
Restrictions apply together. Allowing one scope cannot override another.|Alle Einschränkungen gelten gleichzeitig. Eine Freigabe in einem Bereich hebt die Sperre in einem anderen Bereich nicht auf.|Các hạn chế được áp dụng đồng thời. Cấp quyền trong một phạm vi không gỡ bỏ hạn chế ở phạm vi khác.
Draft offline|Offline entwerfen|Soạn nháp ngoại tuyến
Manual handoff|Manuelle Übergabe|Bàn giao thủ công
Scheduled runs|Geplante Läufe|Lượt chạy theo lịch
Shared memory|Gemeinsames Wissen|Bộ nhớ chung
Role memory|Rollenwissen|Bộ nhớ vai trò
Approve draft|Entwurf genehmigen|Duyệt bản nháp
Record delivery|Zustellung dokumentieren|Ghi nhận việc gửi
permission|Berechtigung aktualisiert|Đã cập nhật quyền hạn
Preferences|Einstellungen für dieses Gerät|Tùy chọn thiết bị
Theme|Design|Giao diện
Light|Hell|Sáng
Dark|Dunkel|Tối
System|System|Hệ thống
High contrast|Hoher Kontrast|Độ tương phản cao
Text size|Textgröße|Cỡ chữ
Desktop notifications|Desktop-Benachrichtigungen|Thông báo trên máy tính
Until you switch workspaces or quit. Alerts never include workspace names or content.|Gilt bis zum Wechsel des Arbeitsbereichs oder zum Beenden. Benachrichtigungen enthalten weder Namen noch Inhalte des Arbeitsbereichs.|Có hiệu lực tới khi đổi không gian hoặc thoát. Thông báo không chứa tên hay nội dung không gian.
Desktop alerts unavailable. Check your inbox for updates.|Keine Desktop-Benachrichtigungen verfügbar. Neuigkeiten finden Sie im Posteingang.|Không thể hiển thị thông báo trên máy tính. Xem thông tin mới trong hộp thư.
Your inbox needs attention.|Neue Einträge im Posteingang.|Bạn có mục mới trong hộp thư.
Keyboard shortcuts|Tastenkombinationen|Phím tắt
Skip to content|Zum Inhalt springen|Chuyển đến nội dung
Workspace navigation|Arbeitsbereichsnavigation|Điều hướng không gian
Enabled schedules|Aktive Zeitpläne|Lịch đang bật
Expired|Abgelaufen|Hết hạn
Expires|Gültig bis|Hết hạn lúc
Acknowledged|Bestätigt|Đã xác nhận
Blocked work|Blockierte Aufgaben|Nhiệm vụ bị chặn
Failed runs|Fehlgeschlagene Läufe|Lượt chạy thất bại
Schedule alert|Zeitplanwarnung|Cảnh báo lịch
Saving edits requires a new review.|Nach dem Speichern ist eine erneute Prüfung erforderlich.|Thay đổi đã lưu cần được duyệt lại.
Compare revisions|Versionen vergleichen|So sánh phiên bản
Team review is read only on this device.|Die Teamprüfung ist auf diesem Gerät schreibgeschützt.|Trên thiết bị này, bạn chỉ có thể xem phần duyệt nhóm.
Submitted by|Eingereicht von|Người gửi
Confirmed by|Bestätigt von|Người xác nhận
Edited by|Bearbeitet von|Người sửa
Recorded by|Erfasst von|Người ghi nhận
withdrawn|Zurückgezogen|Đã thu hồi
always|Immer|Luôn luôn
success|Erfolg|Thành công
worker|Bearbeiter|Người thực hiện
reviewer|Prüfer|Người duyệt
release|Veröffentlichung|Phát hành
marketing|Marketing|Tiếp thị
missed|Verpasst|Đã bỏ lỡ
blocked|Blockiert|Bị chặn
Task released|Aufgabe freigegeben|Đã trả lại nhiệm vụ
Handoff sent|Übergabe gesendet|Đã gửi bàn giao
worker-start|Hintergrunddienst gestartet|Đã khởi động tiến trình nền
worker-stop|Hintergrunddienst gestoppt|Đã dừng tiến trình nền
retry_wait|Warten auf Wiederholung|Chờ thử lại
needs_reconciliation|Abgleich erforderlich|Cần đối chiếu
memory-review-due|Notizen zur Prüfung archiviert|Đã lưu trữ ghi chú để xem xét
note-propose|Notiz vorgeschlagen|Đã đề xuất ghi chú
note-pin|Anheftung geändert|Đã thay đổi trạng thái ghim
note-remove|Notiz entfernt|Đã xóa ghi chú
git-plan|Git-Aufgabe geplant|Đã lập kế hoạch cho nhiệm vụ Git
git-checkout-intent|Anlegen des Arbeitsverzeichnisses angefordert|Đã yêu cầu tạo thư mục làm việc Git
git-checkout|Git-Arbeitsverzeichnis angelegt|Đã tạo thư mục làm việc Git
git-checkout-failed|Git-Arbeitsverzeichnis konnte nicht angelegt werden|Không tạo được thư mục làm việc Git
git-stage-intent|Übernahme in den Git-Index angefordert|Đã yêu cầu đưa thay đổi vào vùng chờ Git
git-stage|Git-Index aktualisiert|Đã cập nhật vùng chờ Git
git-stage-failed|Git-Index konnte nicht aktualisiert werden|Không cập nhật được vùng chờ Git
git-commit-intent|Lokaler Commit angefordert|Đã yêu cầu tạo commit cục bộ
git-commit|Lokaler Commit erstellt|Đã tạo commit cục bộ
git-commit-failed|Lokaler Commit fehlgeschlagen|Không tạo được commit cục bộ
git-reconcile|Git-Status abgeglichen|Đã đối chiếu trạng thái Git
git-handoff-pin|GitHub-Ziel festgelegt|Đã ghim đích GitHub
git-handoff-unpin|GitHub-Ziel entfernt|Đã bỏ ghim đích GitHub
git-handoff-observe|GitHub-Nachweise erfasst|Đã ghi nhận bằng chứng GitHub
git-handoff-mark|Manuelle GitHub-Aktion vorgemerkt|Đã dành thao tác GitHub để thực hiện thủ công
post_metrics|Kennzahlen aktualisiert|Đã cập nhật chỉ số
spend-config|Ausgabenlimits aktualisiert|Đã cập nhật hạn mức chi tiêu
spend-reserve|Betrag reserviert|Đã giữ tiền
spend-settle|Ausgaben erfasst|Đã ghi nhận chi phí
spend-release|Reservierung aufgehoben|Đã giải tỏa khoản tiền giữ
spend-reconcile|Ausgaben abgeglichen|Đã đối soát chi phí
evaluate-skill|Fähigkeit bewertet|Đã đánh giá kỹ năng
activity-config|Verlaufseinstellungen aktualisiert|Đã cập nhật cài đặt lịch sử
activity-clear|Sichtbarer Verlauf geleert|Đã xóa lịch sử hiển thị
activity-recover|Verlauf wiederhergestellt|Đã khôi phục lịch sử
activity-export-requested|Verlaufsexport angefordert|Đã yêu cầu xuất lịch sử
connect|Verbindung gespeichert|Đã lưu kết nối
disconnect|Verbindung getrennt|Đã ngắt kết nối
supervised-authorized|Beaufsichtigter Lauf genehmigt|Đã duyệt lượt chạy có giám sát
supervised-result|Ergebnis des beaufsichtigten Laufs erfasst|Đã ghi nhận kết quả chạy có giám sát
restricted-interrupted|Eingeschränkter Lauf unterbrochen|Đã gián đoạn lượt chạy bị giới hạn
uncertain|Ergebnis unklar|Chưa rõ kết quả
mcp-echo-authorized|MCP-Echo genehmigt|Đã duyệt MCP Echo
mcp-echo-verified|MCP-Echo geprüft|Đã xác minh MCP Echo
init|Arbeitsbereich erstellt|Đã tạo không gian
agent|Mitglied gespeichert|Đã lưu thành viên
task|Aufgabe gespeichert|Đã lưu nhiệm vụ
claim|Aufgabe übernommen|Đã nhận việc
complete|Aufgabe abgeschlossen|Đã hoàn thành công việc
ack|Nachricht bestätigt|Đã xác nhận tin
start|Lauf angefordert|Đã yêu cầu chạy
schedule|Zeitplan gespeichert|Đã lưu lịch
scheduled|Eingeplant|Đã lên lịch
unschedule|Zeitplan entfernt|Đã xóa lịch
decide|Entscheidung gespeichert|Đã lưu quyết định
cancel|Abgebrochen|Đã hủy
receipt|Beleg erfasst|Đã ghi nhận biên nhận
skill|Fähigkeit gespeichert|Đã lưu kỹ năng
review-skill|Fähigkeit geprüft|Đã duyệt kỹ năng
edit|Entwurf bearbeitet|Đã sửa bản nháp
result|Ergebnis eingereicht|Đã gửi kết quả
note|Notiz aktualisiert|Đã cập nhật ghi chú
pause-all|Arbeitsbereich pausiert|Đã tạm dừng không gian
resume|Fortgesetzt|Đã tiếp tục
emergency|Notstopp|Dừng khẩn cấp
restore|Sicherung wiederhergestellt|Đã khôi phục bản sao lưu
grant|Zugriff erteilt|Đã cấp quyền
revoke|Zugriff entzogen|Đã thu hồi quyền
budget|Budget aktualisiert|Đã cập nhật ngân sách
flow_create|Ablauf erstellt|Đã tạo quy trình
flow_advance|Schritt aktualisiert|Đã cập nhật bước
flow_cancel|Ablauf abgebrochen|Đã hủy quy trình
post_create|Entwurf erstellt|Đã tạo bản nháp
post_confirm|Freigabestatus bestätigt|Đã xác nhận phát hành
post_edit|Text geändert|Đã sửa nội dung
post_decide|Text geprüft|Đã duyệt nội dung
post_receipt|Zustellung dokumentiert|Đã ghi nhận giao nhận
Copy reviewed context and return a plain-text draft.|Geprüften Kontext kopieren und Entwurf als Klartext zurückgeben.|Sao chép ngữ cảnh đã duyệt và trả lại bản nháp dạng văn bản.
Deterministic local fixture. No inference.|Reproduzierbare lokale Demo ohne Modellaufruf.|Mẫu cục bộ có kết quả cố định. Không gọi mô hình.
Simulated CLI. No processes.|Simulierte CLI ohne externe Prozesse.|Mô phỏng CLI. Không tạo tiến trình.
Simulated local model.|Simuliertes lokales Modell.|Mô phỏng mô hình cục bộ.
Simulated provider error.|Simulierter Anbieterfehler.|Mô phỏng lỗi nhà cung cấp.
Simulated timeout.|Simulierte Zeitüberschreitung.|Mô phỏng quá thời gian.
Interrupted fixture stream.|Unterbrochener Testdatenstrom.|Luồng dữ liệu mẫu bị ngắt.
Invalid response fixture.|Ungültige Testantwort.|Phản hồi mẫu không hợp lệ.
Denied tool fixture.|Simulierter verweigerter Werkzeugzugriff.|Mô phỏng công cụ bị từ chối.
Use your own signed-in terminal. Automated execution requires a verified sandbox.|Eigenes angemeldetes Terminal verwenden. Automatische Ausführung erfordert eine verifizierte Sandbox.|Dùng terminal đã đăng nhập của bạn. Tự động chạy cần môi trường cô lập đã xác minh.
Use your own terminal. Hooks and session isolation are unverified.|Eigenes Terminal verwenden. Hooks und Sitzungsisolierung sind ungeprüft.|Dùng terminal của bạn. Hook và cách ly phiên chưa được xác minh.
Use your own terminal. Tool isolation is unverified.|Eigenes Terminal verwenden. Werkzeugisolierung ist ungeprüft.|Dùng terminal của bạn. Cách ly công cụ chưa được xác minh.
Loopback does not establish a local processing destination.|Eine Loopback-Adresse belegt keine lokale Verarbeitung.|Địa chỉ loopback không đảm bảo xử lý cục bộ.
Requires model and destination verification.|Modell und Verarbeitungsort müssen geprüft werden.|Cần xác minh mô hình và nơi xử lý.
Separate billing. Requires approved API account and cost bound.|Separate Abrechnung. Genehmigtes API-Konto und Kostenobergrenze erforderlich.|Tính phí riêng. Cần tài khoản API được duyệt và giới hạn chi phí.
Requires a trusted administrator and a restricted runner.|Vertrauenswürdige Administration und eingeschränkte Laufzeit erforderlich.|Cần quản trị viên đáng tin cậy và môi trường hạn chế.
already exists|Arbeitsbereich bereits vorhanden|Không gian đã tồn tại
permission denied|Zugriff verweigert|Truy cập bị từ chối
review skill first|Zuerst die Fähigkeit prüfen|Duyệt kỹ năng trước
claim task first|Zuerst Aufgabe übernehmen|Nhận nhiệm vụ trước
already assigned|Bereits zugewiesen|Đã được giao
workspace paused|Arbeitsbereich pausiert|Không gian đang tạm dừng
monthly limit reached|Monatslimit erreicht|Đã đạt giới hạn tháng
unfinished dependency|Abhängige Aufgabe noch offen|Nhiệm vụ phụ thuộc chưa hoàn thành
capacity reached|Kapazitätsgrenze erreicht|Đã đạt giới hạn
manager cycle|Zyklische Berichtsstruktur|Quan hệ quản lý tạo vòng lặp
release claim first|Zuerst Aufgabe freigeben|Trả lại nhiệm vụ trước
inactive or unknown member|Inaktives oder unbekanntes Mitglied|Thành viên không hoạt động hoặc không tồn tại
stale or invalid review|Veraltete oder ungültige Prüfung|Yêu cầu duyệt đã cũ hoặc không hợp lệ
version conflict, refresh and retry|Versionskonflikt. Aktualisieren und erneut versuchen.|Xung đột phiên bản. Tải lại và thử lại.
Quit|Beenden|Thoát
Propose skill revision|Überarbeitung vorschlagen|Đề xuất sửa kỹ năng
Example|Beispiel|Ví dụ
Text only|Nur Text|Chỉ văn bản
Successful attempts|Erfolgreiche Versuche|Lần thành công
Cost unknown|Kosten unbekannt|Chưa rõ chi phí
Run|Lauf|Lượt chạy
Based on|Ausgangsversion|Dựa trên
Offline snapshot|Offline-Kopie|Bản lưu ngoại tuyến
Previously approved|Früher genehmigt|Đã được duyệt trước đây
Restore snapshot|Gespeicherte Kopie wiederherstellen|Khôi phục bản lưu
Restore the exact saved copy for all assigned agents.|Gespeicherte Kopie für alle zugewiesenen Agenten wiederherstellen.|Khôi phục nguyên bản đã lưu cho tất cả tác nhân được phân công.
restore-skill|Gespeicherte Kopie wiederhergestellt|Đã khôi phục bản lưu
Approve and track folder again|Genehmigen und Ordner wieder verfolgen|Duyệt và tiếp tục theo dõi thư mục
This revision is no longer available.|Diese Version ist nicht mehr verfügbar.|Phiên bản này không còn khả dụng.
This skill uses a saved copy. Folder changes are ignored until you approve the folder again.|Diese Fähigkeit verwendet eine gespeicherte Kopie. Änderungen am Ordner werden erst nach erneuter Genehmigung berücksichtigt.|Kỹ năng này dùng bản lưu. Thay đổi trong thư mục sẽ bị bỏ qua đến khi bạn duyệt lại thư mục.
Restore the exact saved copy for all assigned agents. This leaves the folder untouched and ignores later folder changes until you approve it again.|Gespeicherte Kopie für alle zugewiesenen Agenten wiederherstellen. Der Ordner bleibt unverändert. Spätere Änderungen daran werden erst nach erneuter Genehmigung berücksichtigt.|Khôi phục nguyên bản đã lưu cho tất cả tác nhân được phân công. Thư mục không thay đổi. Các thay đổi sau này sẽ bị bỏ qua đến khi bạn duyệt lại thư mục.
Changing the active skill cancels its live runs and sends undelivered drafts back for review.|Bei einem Wechsel werden laufende Aufträge dieser Fähigkeit abgebrochen und noch nicht zugestellte Entwürfe zur erneuten Prüfung vorgelegt.|Thay đổi kỹ năng đang dùng sẽ hủy các lượt đang chạy và chuyển bản nháp chưa gửi về để duyệt lại.
The active version changed. Propose a revision from a run using the current version.|Die aktive Version hat sich geändert. Verwenden Sie für den Vorschlag einen Lauf mit der aktuellen Version.|Phiên bản đang dùng đã thay đổi. Hãy đề xuất chỉnh sửa từ lượt chạy dùng phiên bản hiện tại.
Instruction found|Anweisung gefunden|Đã tìm thấy chỉ dẫn
Instruction missing|Anweisung fehlt|Thiếu chỉ dẫn
Edit the skill body and propose a new revision before approval.|Ändern Sie den Anweisungstext und schlagen Sie vor der Genehmigung eine neue Version vor.|Chỉnh sửa nội dung kỹ năng và đề xuất phiên bản mới trước khi duyệt.
Sanitized example|Bereinigtes Beispiel|Ví dụ đã lọc dữ liệu
Remove private data and secrets. Maximum 2,048 bytes.|Private Daten und Geheimnisse entfernen. Höchstens 2.048 Byte.|Xóa dữ liệu riêng tư và thông tin bí mật. Tối đa 2.048 byte.
Expected instruction|Erwartete Anweisung|Chỉ dẫn mong đợi
Exact text, up to 512 bytes.|Genauer Wortlaut, bis zu 512 Byte.|Nguyên văn, tối đa 512 byte.
Check skill text|Anweisung prüfen|Kiểm tra nội dung kỹ năng
Only the SKILL.md body is searched for the exact instruction. The example is context only. No model runs.|Nur der Haupttext von SKILL.md wird nach dem genauen Wortlaut durchsucht. Das Beispiel dient nur als Kontext. Es wird kein Modell ausgeführt.|Chỉ tìm nguyên văn chỉ dẫn trong phần nội dung của SKILL.md. Ví dụ chỉ cung cấp ngữ cảnh. Không chạy mô hình.
use a short sanitized example and expected instruction|Verwenden Sie ein kurzes, bereinigtes Beispiel und die erwartete Anweisung.|Dùng ví dụ ngắn đã lọc dữ liệu và chỉ dẫn mong đợi.
skill proposal requires the active revision of a finished run|Verwenden Sie einen abgeschlossenen Lauf mit der aktiven Version der Fähigkeit.|Đề xuất phải dùng phiên bản đang hoạt động từ một lượt chạy đã kết thúc.
failed check or superseded proposal base|Prüfung fehlgeschlagen oder Ausgangsversion veraltet.|Kiểm tra thất bại hoặc phiên bản gốc của đề xuất đã cũ.
Input|Eingabe|Đầu vào
Expected text|Erwarteter Text|Nội dung mong đợi
Export|Exportieren|Xuất
Work|Aufgaben|Công việc
Inbox|Posteingang|Hộp thư
Organization|Organisation|Tổ chức
Agents|Agenten|Tác nhân
Skills|Fähigkeiten|Kỹ năng
Assigned skills|Zugewiesene Fähigkeiten|Kỹ năng được giao
The agent chooses which reviewed skills to use for each task. Preview shows the instructions shared with it.|Der Agent wählt für jede Aufgabe aus den geprüften Fähigkeiten. Die Vorschau zeigt die übermittelten Anweisungen.|Tác nhân chọn kỹ năng đã duyệt cho từng nhiệm vụ. Bản xem trước hiển thị hướng dẫn được chia sẻ.
Review a skill in Skills before running this agent.|Prüfen Sie vor dem Start eine Fähigkeit unter Fähigkeiten.|Duyệt một kỹ năng trong mục Kỹ năng trước khi chạy tác nhân.
Available skills|Verfügbare Fähigkeiten|Kỹ năng có sẵn
Reported skills|Gemeldete Fähigkeiten|Kỹ năng đã báo cáo
Not reported|Keine Angabe|Chưa báo cáo
None|Keine|Không có
Agent chooses|Agent wählt|Tác nhân tự chọn
Limit this run|Diesen Lauf einschränken|Giới hạn lần chạy này
Leave all unchecked to offer every assigned skill. Select a subset to limit this run.|Ohne Auswahl stehen alle zugewiesenen Fähigkeiten zur Verfügung. Wählen Sie eine Teilmenge für diesen Lauf.|Để trống để cho phép tất cả kỹ năng đã giao. Chọn một số kỹ năng để giới hạn lần chạy này.
Memory|Wissen|Bộ nhớ
Schedules|Zeitpläne|Lịch chạy
Workflows|Abläufe|Quy trình
Activity|Aktivität|Hoạt động
Settings|Einstellungen|Cài đặt
Outbox|Postausgang|Hộp thư đi
Handoffs|Übergaben|Bàn giao
Browser|Browser|Trình duyệt
Browser profiles|Browser-Profile|Hồ sơ trình duyệt
Browser viewport|Browser-Ansicht|Khung trình duyệt
Waiting for the page…|Seite wird geladen…|Đang chờ trang…
Agent access|Agentenzugriff|Quyền truy cập của tác nhân
No agent has access to this profile.|Kein Agent hat Zugriff auf dieses Profil.|Chưa tác nhân nào có quyền dùng hồ sơ này.
steps left|Schritte übrig|bước còn lại
Agent ID|Agenten-ID|ID tác nhân
Choose an objective|Ziel auswählen|Chọn mục tiêu
Read pages|Seiten lesen|Đọc trang
Read, click and fill non-sensitive fields|Lesen, klicken und unkritische Felder ausfüllen|Đọc, nhấp và điền các trường không nhạy cảm
Authorize for 60 minutes|Für 60 Minuten freigeben|Cấp quyền trong 60 phút
Agents can browse public HTTPS sites using this profile’s sessions. Profile changes end access. Authorize one-time writes in the CLI.|Agenten können öffentliche HTTPS-Seiten mit den Sitzungen dieses Profils besuchen. Profiländerungen beenden den Zugriff. Einmalige Schreibvorgänge über die CLI freigeben.|Tác nhân có thể duyệt các trang HTTPS công khai bằng các phiên của hồ sơ này. Thay đổi hồ sơ sẽ chấm dứt quyền truy cập. Cấp quyền ghi một lần qua CLI.
No browser profile yet. Add one under Settings, Browser profiles.|Noch kein Browser-Profil. Legen Sie eines unter Einstellungen, Browser-Profile an.|Chưa có hồ sơ trình duyệt. Thêm hồ sơ trong Cài đặt, Hồ sơ trình duyệt.
Public HTTPS browsing across sites|Öffentliche HTTPS-Seiten frei aufrufen|Duyệt các trang HTTPS công khai
The agent will act in this tab as|Der Agent handelt in diesem Tab als|Tác nhân sẽ thao tác trong thẻ này với tài khoản
Profile|Profil|Hồ sơ
Verified account|Bestätigtes Konto|Tài khoản đã xác minh
Account not verified|Konto nicht bestätigt|Chưa xác minh tài khoản
Account verified|Konto bestätigt|Đã xác minh tài khoản
The embedded browser engine is not installed or not pinned. Set it up under Settings, Browser profiles. Handoffs keep working.|Die eingebettete Browser-Engine ist nicht installiert oder nicht festgelegt. Richten Sie sie unter Einstellungen, Browser-Profile ein. Übergaben funktionieren weiterhin.|Chưa cài hoặc chưa ghim bộ máy trình duyệt nhúng. Thiết lập trong Cài đặt, Hồ sơ trình duyệt. Bàn giao vẫn hoạt động.
Human-only mode. Agents cannot see or act in this tab, and nothing you type is recorded.|Nur-Mensch-Modus. Agenten können diesen Tab weder sehen noch bedienen, und Ihre Eingaben werden nicht aufgezeichnet.|Chế độ chỉ dành cho người. Tác nhân không thể xem hay thao tác trong thẻ này, và nội dung bạn nhập không được ghi lại.
Sign in|Anmelden|Đăng nhập
I have finished signing in|Ich habe mich angemeldet|Tôi đã đăng nhập xong
Give control to agent|Steuerung an Agenten übergeben|Trao quyền điều khiển cho tác nhân
Take over|Übernehmen|Giành lại quyền điều khiển
Revoke access|Zugriff entziehen|Thu hồi quyền truy cập
Delete the local session data of this profile? Agent access is revoked. This does not sign you out on the website and cannot be undone.|Lokale Sitzungsdaten dieses Profils löschen? Der Agentenzugriff wird entzogen. Sie werden dadurch nicht von der Website abgemeldet, und der Vorgang kann nicht rückgängig gemacht werden.|Xóa dữ liệu phiên cục bộ của hồ sơ này? Quyền của tác nhân sẽ bị thu hồi. Thao tác này không đăng xuất bạn khỏi trang web và không thể hoàn tác.
Clear local session|Lokale Sitzung löschen|Xóa phiên cục bộ
Last verified|Zuletzt bestätigt|Xác minh lần cuối
A profile keeps one signed-in browser session for this workspace. Agents never receive passwords, cookies or raw browser control.|Ein Profil speichert eine angemeldete Browser-Sitzung für diesen Arbeitsbereich. Agenten erhalten niemals Passwörter, Cookies oder direkte Browser-Steuerung.|Mỗi hồ sơ giữ một phiên trình duyệt đã đăng nhập cho không gian làm việc này. Tác nhân không bao giờ nhận mật khẩu, cookie hay quyền điều khiển trình duyệt trực tiếp.
Browser engine|Browser-Engine|Bộ máy trình duyệt
No engine is pinned. See docs/browser.md for build steps.|Keine Engine festgelegt. Die Build-Schritte stehen in docs/browser.md.|Chưa ghim bộ máy nào. Xem các bước dựng trong docs/browser.md.
Path to obscura.exe|Pfad zu obscura.exe|Đường dẫn tới obscura.exe
Compute SHA-256|SHA-256 berechnen|Tính SHA-256
Pin this engine after comparing the digest|Engine nach Vergleich der Prüfsumme festlegen|Ghim bộ máy này sau khi đối chiếu mã băm
Profiles|Profile|Hồ sơ
No expected account|Kein erwartetes Konto|Chưa có tài khoản dự kiến
Delete this profile and its local session data? This does not sign you out on the website and cannot be undone.|Dieses Profil und seine lokalen Sitzungsdaten löschen? Sie werden dadurch nicht von der Website abgemeldet, und der Vorgang kann nicht rückgängig gemacht werden.|Xóa hồ sơ này và dữ liệu phiên cục bộ của nó? Thao tác này không đăng xuất bạn khỏi trang web và không thể hoàn tác.
Start, account check and write sites (HTTPS origins, separated by spaces)|Startseite, Kontoprüfung und Schreibzugriff (HTTPS-Ursprünge, durch Leerzeichen getrennt)|Trang bắt đầu, kiểm tra tài khoản và ghi dữ liệu (nguồn HTTPS, cách nhau bằng dấu cách)
Expected account|Erwartetes Konto|Tài khoản dự kiến
Account check page|Seite zur Kontoprüfung|Trang kiểm tra tài khoản
JSON pointer to the account on that page|JSON-Zeiger auf das Konto auf dieser Seite|Con trỏ JSON tới tài khoản trên trang đó
Or a CSS selector that shows the account|Oder ein CSS-Selektor, der das Konto anzeigt|Hoặc bộ chọn CSS hiển thị tài khoản
Start page|Startseite|Trang bắt đầu
Saving changes ends existing agent access to this profile. Stop the browser before editing.|Beim Speichern endet der bestehende Agentenzugriff auf dieses Profil. Stoppen Sie den Browser vor dem Bearbeiten.|Lưu thay đổi sẽ chấm dứt quyền hiện có của tác nhân với hồ sơ này. Hãy dừng trình duyệt trước khi chỉnh sửa.
New browser profile|Neues Browser-Profil|Hồ sơ trình duyệt mới
Session data stays on this computer in a private folder readable only by your Windows account. It is not encrypted and is never exported or backed up by Agent Desk.|Sitzungsdaten bleiben auf diesem Computer in einem privaten Ordner, den nur Ihr Windows-Konto lesen kann. Sie sind nicht verschlüsselt und werden von Agent Desk weder exportiert noch gesichert.|Dữ liệu phiên nằm trên máy tính này trong thư mục riêng chỉ tài khoản Windows của bạn đọc được. Dữ liệu không được mã hóa và Agent Desk không bao giờ xuất hay sao lưu nó.
Paused. Nobody has control|Pausiert. Niemand hat die Steuerung|Đã tạm dừng. Không ai điều khiển
You have control|Sie haben die Steuerung|Bạn đang điều khiển
The agent has control|Der Agent hat die Steuerung|Tác nhân đang điều khiển
Not running|Nicht gestartet|Không chạy
Pinned file is missing|Festgelegte Datei fehlt|Thiếu tệp đã ghim
Opened in human-only mode|Im Nur-Mensch-Modus geöffnet|Đã mở ở chế độ chỉ dành cho người
Agent access revoked|Agentenzugriff entzogen|Đã thu hồi quyền của tác nhân
Control given to the agent|Steuerung an den Agenten übergeben|Đã trao quyền điều khiển cho tác nhân
The owner took over|Der Eigentümer hat übernommen|Chủ sở hữu đã giành lại quyền điều khiển
Agent requested human assistance|Der Agent bittet um Hilfe|Tác nhân yêu cầu người hỗ trợ
Automation suspended: account not verified|Automatisierung ausgesetzt: Konto nicht bestätigt|Tạm ngừng tự động: chưa xác minh tài khoản
Paused after repeated steps without progress|Nach wiederholten Schritten ohne Fortschritt pausiert|Tạm dừng sau nhiều bước lặp không tiến triển
Sign in again to continue. The task is kept.|Melden Sie sich erneut an, um fortzufahren. Die Aufgabe bleibt erhalten.|Đăng nhập lại để tiếp tục. Nhiệm vụ được giữ nguyên.
The expected account could not be verified. The tab stays in human-only mode.|Das erwartete Konto konnte nicht bestätigt werden. Der Tab bleibt im Nur-Mensch-Modus.|Không xác minh được tài khoản dự kiến. Thẻ vẫn ở chế độ chỉ dành cho người.
Automation paused: repeated steps made no progress.|Automatisierung pausiert: Wiederholte Schritte brachten keinen Fortschritt.|Tự động đã tạm dừng: các bước lặp lại không tiến triển.
The browser stopped. Open it again. Work is kept.|Der Browser wurde beendet. Öffnen Sie ihn erneut. Die Arbeit bleibt erhalten.|Trình duyệt đã dừng. Hãy mở lại. Công việc được giữ nguyên.
The start page could not be opened.|Die Startseite konnte nicht geöffnet werden.|Không mở được trang bắt đầu.
The embedded browser engine is missing or its pinned digest changed. Manual Handoffs and other features still work.|Die eingebettete Browser-Engine fehlt oder ihre festgelegte Prüfsumme hat sich geändert. Manuelle Übergaben und andere Funktionen arbeiten weiter.|Thiếu bộ máy trình duyệt nhúng hoặc mã băm đã ghim đã thay đổi. Bàn giao thủ công và các tính năng khác vẫn hoạt động.
Open the desktop or start agentdesk worker start before using a browser session.|Öffnen Sie die Desktop-App oder führen Sie agentdesk worker start aus, bevor Sie eine Browser-Sitzung verwenden.|Mở ứng dụng máy tính hoặc chạy agentdesk worker start trước khi dùng phiên trình duyệt.
This browser profile is open in another Agent Desk process.|Dieses Browser-Profil ist in einem anderen Agent-Desk-Prozess geöffnet.|Hồ sơ trình duyệt này đang mở trong một tiến trình Agent Desk khác.
Open this browser profile first.|Öffnen Sie zuerst dieses Browser-Profil.|Hãy mở hồ sơ trình duyệt này trước.
Control of this tab changed. Check the browser panel before continuing.|Die Steuerung dieses Tabs hat gewechselt. Prüfen Sie das Browser-Panel, bevor Sie fortfahren.|Quyền điều khiển thẻ này đã thay đổi. Kiểm tra bảng trình duyệt trước khi tiếp tục.
That destination is not approved for this browser profile.|Dieses Ziel ist für dieses Browser-Profil nicht freigegeben.|Đích này chưa được duyệt cho hồ sơ trình duyệt này.
The signed-in account could not be verified. Sign in again in the browser panel.|Das angemeldete Konto konnte nicht bestätigt werden. Melden Sie sich im Browser-Panel erneut an.|Không xác minh được tài khoản đã đăng nhập. Hãy đăng nhập lại trong bảng trình duyệt.
Open|Öffnen|Mở
Stop|Stoppen|Dừng
Pause|Pausieren|Tạm dừng
Delete|Löschen|Xóa
Closed|Geschlossen|Đã đóng
Connected|Verbunden|Đã kết nối
New handoff|Neue Übergabe|Bàn giao mới
Source run|Quelllauf|Lượt chạy nguồn
Open destination|Ziel öffnen|Mở đích
Drag draft|Entwurf ziehen|Kéo bản nháp
Drop cancelled. Use the copy option if the editor blocks drops.|Ablegen abgebrochen. Kopieren Sie den Text, falls der Editor das Ablegen blockiert.|Thao tác thả đã bị hủy. Dùng nút sao chép nếu trình soạn thảo chặn thả.
Copy and open Reddit|Kopieren und Reddit öffnen|Sao chép và mở Reddit
Draft copied. Press Ctrl+V in the reply box.|Entwurf kopiert. Drücken Sie Strg+V im Antwortfeld.|Đã sao chép bản nháp. Nhấn Ctrl+V trong ô trả lời.
Drop into an open reply box to insert the text. Review before posting.|In das offene Antwortfeld ziehen und vor dem Veröffentlichen prüfen.|Thả vào ô trả lời đang mở để chèn nội dung. Kiểm tra trước khi đăng.
Prefill Reddit post|Reddit-Beitrag ausfüllen|Điền trước bài đăng Reddit
Prefill X post|X-Beitrag ausfüllen|Điền trước bài đăng X
Prefill X reply|X-Antwort ausfüllen|Điền trước câu trả lời trên X
Prefill puts the saved draft in the browser URL. Check the account and destination before posting.|Beim Ausfüllen steht der gespeicherte Entwurf in der Browser-URL. Vor dem Veröffentlichen Konto und Ziel prüfen.|Nội dung nháp sẽ xuất hiện trong URL của trình duyệt. Kiểm tra tài khoản và đích trước khi đăng.
Open reference|Referenz öffnen|Mở tài liệu tham khảo
Open published post|Veröffentlichung öffnen|Mở bài đã đăng
posted|Veröffentlicht|Đã đăng
Posted manually|Manuell veröffentlicht|Đã đăng thủ công
Team notified|Team informiert|Đã thông báo cho nhóm
I posted this|Ich habe dies veröffentlicht|Tôi đã đăng nội dung này
Objective|Ziel|Mục tiêu
An active objective is required.|Ein aktives Ziel ist erforderlich.|Cần có một mục tiêu đang hoạt động.
Record a post you already published. This sends an internal update only.|Erfassen Sie eine bereits erfolgte Veröffentlichung. Nur das Team wird informiert.|Ghi nhận bài bạn đã đăng. Chỉ gửi cập nhật nội bộ.
Public link to your post or reply (optional)|Öffentlicher Link zu Ihrem Beitrag oder Ihrer Antwort (optional)|Liên kết công khai đến bài đăng hoặc câu trả lời (không bắt buộc)
Leave blank to use the saved destination.|Leer lassen, um das gespeicherte Ziel zu verwenden.|Để trống để dùng địa chỉ đích đã lưu.
Exact text you posted|Veröffentlichter Wortlaut|Nội dung chính xác bạn đã đăng
Note for the team|Hinweis für das Team|Ghi chú cho nhóm
Review report|Meldung prüfen|Xem lại báo cáo
Confirm and notify team|Bestätigen und Team informieren|Xác nhận và thông báo cho nhóm
Notify team|Team informieren|Thông báo cho nhóm
Source changed since this handoff was created.|Die Quelle wurde seit der Übergabe geändert.|Nguồn đã thay đổi kể từ khi tạo bàn giao.
A newer revision exists. Copy your edits before reloading.|Es gibt eine neuere Version. Kopieren Sie Ihre Änderungen vor dem Neuladen.|Có phiên bản mới hơn. Hãy sao chép thay đổi trước khi tải lại.
Discard edits|Änderungen verwerfen|Bỏ thay đổi
Add to handoffs|Zu Übergaben hinzufügen|Thêm vào bàn giao
Save handoff|Übergabe speichern|Lưu bàn giao
Draft text|Entwurfstext|Nội dung nháp
Reference|Referenz|Tài liệu tham khảo
Review note|Prüfhinweis|Ghi chú duyệt
Copy draft|Entwurf kopieren|Sao chép bản nháp
Copied|Kopiert|Đã sao chép
Copy manually|Manuell kopieren|Sao chép thủ công
All statuses|Alle Status|Mọi trạng thái
hold|Zurückgestellt|Tạm hoãn
Ready for review|Bereit zur Prüfung|Sẵn sàng xem xét
Editing a handoff never sends or approves the original.|Das Bearbeiten einer Übergabe versendet das Original nicht und gibt es nicht frei.|Chỉnh sửa bàn giao không gửi hay phê duyệt bản gốc.
Add a successful run from Activity or write a draft here.|Übernehmen Sie einen erfolgreichen Lauf aus der Aktivität oder schreiben Sie hier einen Entwurf.|Thêm một lượt chạy thành công từ Hoạt động hoặc soạn bản nháp tại đây.
Review notes are required for held or skipped drafts.|Zurückgestellte oder übersprungene Entwürfe benötigen einen Prüfhinweis.|Cần có ghi chú khi tạm hoãn hoặc bỏ qua bản nháp.
Overview|Übersicht|Tổng quan
Team|Team|Nhóm
Automation|Automatisierung|Tự động hóa
Workspace|Arbeitsbereich|Không gian
New workspace|Neuer Arbeitsbereich|Không gian mới
Create workspace|Arbeitsbereich erstellen|Tạo không gian
About Agent Desk|Über Agent Desk|Giới thiệu về Agent Desk
An open-source platform for managing humans and AI agents.|Eine Open-Source-Plattform zur Verwaltung von Menschen und KI-Agenten.|Nền tảng mã nguồn mở để quản lý con người và tác nhân AI.
Website|Website|Trang web
License|Lizenz|Giấy phép
Apache-2.0 (proposed)|Apache-2.0 (vorgeschlagen)|Apache-2.0 (đề xuất)
Agent Desk runs independently of Corely.|Agent Desk läuft unabhängig von Corely.|Agent Desk hoạt động độc lập với Corely.
Choose a starting point|Vorlage wählen|Chọn mẫu bắt đầu
Everything stays on this device. Schedules start disabled.|Alle Daten bleiben auf diesem Gerät. Zeitpläne sind zunächst deaktiviert.|Dữ liệu nằm trên thiết bị này. Lịch chạy ban đầu bị tắt.
Blank|Leer|Trống
Start with just an owner.|Nur mit einem Inhaber starten.|Chỉ có chủ sở hữu.
Solo founder|Einzelgründung|Nhà sáng lập độc lập
Eight roles and daily schedules.|Acht Rollen mit Tagesplänen.|Tám vai trò và lịch hằng ngày.
Existing team|Bestehendes Team|Nhóm hiện có
Six people and a marketing assistant.|Sechs Personen und ein Marketingassistent.|Sáu người và trợ lý tiếp thị.
Open demo|Demo öffnen|Mở bản thử
Try a sample task with the offline simulator.|Beispielaufgabe im Offline-Simulator testen.|Thử nhiệm vụ mẫu với trình mô phỏng ngoại tuyến.
Software team|Softwareteam|Nhóm phần mềm
Product and engineering.|Produkt und Entwicklung.|Sản phẩm và kỹ thuật.
Marketing team|Marketingteam|Nhóm tiếp thị
Plan research and content.|Recherche und Inhalte planen.|Lập kế hoạch nghiên cứu và nội dung.
Personal office|Persönliches Büro|Văn phòng cá nhân
Organize individual work.|Eigene Aufgaben organisieren.|Quản lý công việc cá nhân.
Workspace ID|Arbeitsbereich-ID|Mã không gian
Lowercase letters, digits and hyphens|Kleinbuchstaben, Ziffern und Bindestriche|Chữ thường, chữ số và dấu gạch nối
Search workspace|Arbeitsbereich durchsuchen|Tìm trong không gian
Language|Sprache|Ngôn ngữ
Local only|Nur lokal|Chỉ cục bộ
Pause all|Alle pausieren|Tạm dừng tất cả
Resume|Fortsetzen|Tiếp tục
Emergency stop|Notstopp|Dừng khẩn cấp
Confirm|Bestätigen|Xác nhận
Cancel|Abbrechen|Hủy
Close|Schließen|Đóng
Save|Speichern|Lưu
Loading…|Wird geladen…|Đang tải…
Saving…|Wird gespeichert…|Đang lưu…
Retry|Erneut versuchen|Thử lại
Unable to refresh. Information may be stale.|Aktualisierung fehlgeschlagen. Daten eventuell veraltet.|Không thể tải lại. Dữ liệu có thể đã cũ.
No entries yet|Noch keine Einträge|Chưa có mục nào
No results|Keine Treffer|Không có kết quả
New task|Neue Aufgabe|Nhiệm vụ mới
New agent|Neuer Agent|Tác nhân mới
Add person|Person hinzufügen|Thêm người
New skill|Neue Fähigkeit|Kỹ năng mới
New note|Neue Notiz|Ghi chú mới
New schedule|Neuer Zeitplan|Lịch chạy mới
New workflow|Neuer Ablauf|Quy trình mới
New draft|Neuer Entwurf|Bản nháp mới
View all|Alle anzeigen|Xem tất cả
Open tasks|Offene Aufgaben|Nhiệm vụ mở
Active agents|Aktive Agenten|Tác nhân đang hoạt động
Needs review|Prüfung nötig|Cần duyệt
Monthly runs|Monatliche Läufe|Lượt chạy hằng tháng
Recent changes|Letzte Änderungen|Thay đổi gần đây
Daily brief|Tagesbericht|Báo cáo ngày
Review|Prüfen|Duyệt
Edit|Bearbeiten|Chỉnh sửa
Duplicate|Duplizieren|Nhân bản
Next starts|Nächste Starts|Lượt chạy kế tiếp
No schedules enabled|Keine aktiven Zeitpläne|Không có lịch chạy đang bật
No pending decisions|Keine offenen Entscheidungen|Không có quyết định chờ duyệt
Title|Titel|Tiêu đề
Name|Name|Tên
Manager|Vorgesetzter|Quản lý
Role|Rolle|Vai trò
Department|Abteilung|Phòng ban
Runtime|Laufzeit|Môi trường chạy
Goal|Ziel|Mục tiêu
Skill|Fähigkeit|Kỹ năng
Status|Status|Trạng thái
Owner|Verantwortlich|Phụ trách
Priority|Priorität|Ưu tiên
Due|Fällig|Hạn
Acceptance criteria|Abnahmekriterien|Điều kiện nghiệm thu
Dependencies|Abhängigkeiten|Phụ thuộc
Collaborators|Beteiligte|Cộng tác viên
Branch|Branch|Nhánh
Agent|Agent|Tác nhân
Claim|Übernehmen|Nhận
Release|Freigeben|Trả lại
Complete|Abschließen|Hoàn thành
Hand off|Übergeben|Bàn giao
Message|Nachricht|Tin nhắn
Acknowledge|Bestätigen|Xác nhận
Preview|Vorschau|Xem trước
Run now|Jetzt starten|Chạy ngay
Result|Ergebnis|Kết quả
Submit result|Ergebnis einreichen|Gửi kết quả
Approve|Genehmigen|Duyệt
Reject|Ablehnen|Từ chối
Request changes|Änderungen anfordern|Yêu cầu sửa
Destination|Zielort|Đích
Receipt|Beleg|Biên nhận
Record receipt|Beleg erfassen|Ghi nhận biên nhận
Evidence|Nachweis|Bằng chứng
Copy|Text|Nội dung
Source|Quelle|Nguồn
Confidence|Konfidenz|Độ tin cậy
Scope|Bereich|Phạm vi
Note|Notiz|Ghi chú
Pinned|Angeheftet|Đã ghim
Time|Uhrzeit|Thời gian
Time zone|Zeitzone|Múi giờ
Rule|Regel|Quy tắc
Task|Aufgabe|Nhiệm vụ
Enabled|Aktiviert|Đã bật
Remove|Entfernen|Xóa
Budget|Budget|Ngân sách
Backup|Sicherung|Sao lưu
Diagnostics|Diagnose|Chẩn đoán
Filter|Filtern|Lọc
Pagination|Seitennavigation|Phân trang
Page|Seite|Trang
Page number|Seitennummer|Số trang
Go to page|Zur Seite|Đến trang
of|von|trên
Previous page|Vorherige Seite|Trang trước
Next page|Nächste Seite|Trang sau
Back to page controls|Zurück zur Seitennavigation|Quay lại phần chuyển trang
List|Liste|Danh sách
Board|Tafel|Bảng
Chart|Diagramm|Sơ đồ
Add step|Schritt hinzufügen|Thêm bước
After|Nach|Sau
Human review|Menschliche Prüfung|Duyệt thủ công
Done|Erledigt|Hoàn thành
Live confirmation|Veröffentlichungsnachweis|Xác nhận phát hành
Qualified responses|Qualifizierte Antworten|Phản hồi đủ điều kiện
Manual delivery only|Nur manuelle Zustellung|Chỉ gửi thủ công
Import folder|Importordner|Thư mục nhập
History|Verlauf|Lịch sử
Unknown|Unbekannt|Không rõ
Unassigned|Nicht zugewiesen|Chưa giao
Menu|Menü|Trình đơn
Saved|Gespeichert|Đã lưu
Paused|Pausiert|Đã tạm dừng
Cancel active runs and pause new work?|Aktive Läufe abbrechen und neue Aufgaben pausieren?|Hủy lượt chạy hiện tại và tạm dừng công việc mới?
Import template|Vorlage importieren|Nhập mẫu
Review template|Vorlage prüfen|Xem xét mẫu
Template review|Vorlagenprüfung|Kiểm tra mẫu
No access is granted. Schedules start disabled and workflows start as drafts.|Es werden keine Zugriffsrechte erteilt. Zeitpläne sind zunächst deaktiviert, Abläufe beginnen als Entwürfe.|Không cấp quyền truy cập. Lịch chạy ban đầu bị tắt và quy trình ở dạng bản nháp.
Denied capabilities|Gesperrte Funktionen|Khả năng bị từ chối
Task completed|Aufgabe abgeschlossen|Nhiệm vụ đã hoàn thành
Draft approved|Entwurf genehmigt|Bản nháp được phê duyệt
Collect evidence|Nachweise zusammenführen|Tổng hợp bằng chứng
Export template|Vorlage exportieren|Xuất mẫu
Who holds each role?|Wer übernimmt welche Rolle?|Ai đảm nhận từng vai trò?
Changing a seat removes its preset schedules.|Bei einer Änderung entfallen die voreingestellten Zeitpläne dieser Rolle.|Thay đổi vai trò sẽ xóa lịch chạy mặc định của vai trò đó.
Backup ID|Sicherungs-ID|Mã bản sao lưu
Restore backup|Sicherung wiederherstellen|Khôi phục bản sao lưu
Restore replaces this workspace and pauses its runs. Type the workspace ID to confirm.|Die Wiederherstellung ersetzt den Arbeitsbereich und pausiert seine Läufe. Zur Bestätigung die Arbeitsbereich-ID eingeben.|Khôi phục sẽ thay thế không gian và tạm dừng các lượt chạy. Nhập mã không gian để xác nhận.
Backups contain workspace data. Store them privately.|Sicherungen enthalten Arbeitsbereichsdaten. Bewahren Sie sie vertraulich auf.|Bản sao lưu chứa dữ liệu của không gian. Hãy lưu giữ riêng tư.
Repository folder|Repository-Ordner|Thư mục kho mã
14-day report|14-Tage-Bericht|Báo cáo 14 ngày
Date|Datum|Ngày
Access|Zugriff|Quyền truy cập
Only authenticated team members can use these grants.|Nur authentifizierte Teammitglieder können diese Berechtigungen nutzen.|Chỉ thành viên đã xác thực mới sử dụng được các quyền này.
Grant|Erteilen|Cấp quyền
Revoke|Entziehen|Thu hồi
Preparation (min)|Vorbereitung (Min.)|Chuẩn bị (phút)
Review (min)|Prüfung (Min.)|Duyệt (phút)
Corrections|Korrekturen|Sửa đổi
Condition|Bedingung|Điều kiện
human|Mensch|Con người
open|Offen|Mở
claimed|Übernommen|Đã nhận
done|Erledigt|Hoàn thành
active|Aktiv|Đang hoạt động
paused|Pausiert|Tạm dừng
archived|Archiviert|Đã lưu trữ
deleted|Gelöscht|Đã xóa
queued|Eingereiht|Đang chờ
running|Läuft|Đang chạy
succeeded|Erfolgreich|Thành công
failed|Fehlgeschlagen|Thất bại
cancelled|Abgebrochen|Đã hủy
draft|Entwurf|Nháp
pending|Ausstehend|Chờ duyệt
approved|Genehmigt|Đã duyệt
rejected|Abgelehnt|Đã từ chối
changes|Änderungen|Cần sửa
delivered|Zugestellt|Đã giao
reviewed|Geprüft|Đã duyệt
unreviewed|Ungeprüft|Chưa duyệt
enabled|Aktiviert|Đã bật
disabled|Deaktiviert|Đã tắt
true|Ja|Có
false|Nein|Không
private|Privat|Riêng tư
shared|Geteilt|Chia sẻ
manual|Manuell|Thủ công
offline|Offline|Ngoại tuyến
handoff|Übergabe|Bàn giao
ready|Bereit|Sẵn sàng
waiting|Wartend|Đang chờ
skipped|Übersprungen|Đã bỏ qua
completed|Abgeschlossen|Hoàn tất
urgent|Dringend|Khẩn cấp
normal|Normal|Bình thường
high|Hoch|Cao
low|Niedrig|Thấp
Invalid form fields|Ungültige Formularfelder|Các trường trong biểu mẫu không hợp lệ
Invalid workspace page|Ungültige Arbeitsbereichsseite. Aktualisieren Sie die Ansicht.|Trang không gian làm việc không hợp lệ. Hãy tải lại trang.
1–3650|1 bis 3650 Tage|Từ 1 đến 3650 ngày
1–5000|1 bis 5000 Einträge|Từ 1 đến 5000 mục
manual · daily · weekdays · weekly:Mon · custom:Mon,Tue · interval:60:1743500000|manual (manuell) · daily (täglich) · weekdays (Mo–Fr) · weekly:Mon (montags) · custom:Mon,Tue (Mo und Di) · interval:60:1743500000 (alle 60 Minuten ab diesem Unix-Zeitstempel)|manual (thủ công) · daily (hằng ngày) · weekdays (thứ Hai đến thứ Sáu) · weekly:Mon (mỗi thứ Hai) · custom:Mon,Tue (thứ Hai và thứ Ba) · interval:60:1743500000 (mỗi 60 phút từ mốc Unix này)
owner|Inhaber|Chủ sở hữu
codex|Codex CLI|Codex CLI
claude|Claude Code|Claude Code
Open Claude Code|Claude Code öffnen|Mở Claude Code
Open Claude Code and sign in in the terminal with your Claude account. The launcher sends no task input.|Öffne Claude Code und melde dich im Terminal mit deinem Claude-Konto an. Beim Öffnen werden keine Aufgabendaten gesendet.|Mở Claude Code và đăng nhập bằng tài khoản Claude trong cửa sổ dòng lệnh. Trình khởi chạy không gửi nội dung công việc.
Paste the reviewed input into Claude Code and submit the draft below.|Füge die geprüfte Eingabe in Claude Code ein und reiche den Entwurf unten ein.|Dán nội dung đã xem xét vào Claude Code rồi gửi bản nháp ở bên dưới.
Effort|Denkaufwand|Mức suy luận
Sign-in method|Anmeldemethode|Phương thức đăng nhập
Claude account|Claude-Konto|Tài khoản Claude
Anthropic API key|Anthropic-API-Schlüssel|Khóa API Anthropic
Claude Code uses your Claude account sign-in and plan limits. Each send requires approval.|Claude Code verwendet die Anmeldung und die Planlimits Ihres Claude-Kontos. Jede Anfrage erfordert eine Freigabe.|Claude Code dùng đăng nhập và giới hạn gói của tài khoản Claude. Mỗi lần gửi cần được phê duyệt.
Connecting switches the agent to supervised Claude Code. Sign in once with Open Claude Code before the first send.|Durch das Verbinden wechselt der Agent zu beaufsichtigtem Claude Code. Melden Sie sich vor dem ersten Senden einmal über „Claude Code öffnen“ an.|Khi kết nối, tác nhân sẽ chuyển sang Claude Code có giám sát. Hãy đăng nhập một lần bằng Mở Claude Code trước lần gửi đầu tiên.
Claude Code executable path|Pfad zur Claude-Code-Programmdatei|Đường dẫn đến tệp thực thi Claude Code
Claude Code uses Anthropic API billing. Each send requires approval.|Für Claude Code gelten die Abrechnung der Anthropic API und eine Freigabe pro Anfrage.|Claude Code dùng hóa đơn API Anthropic. Mỗi lần gửi cần được phê duyệt.
Connecting switches the agent to supervised Claude Code. Confirm only after setting a spending limit in the Anthropic Console.|Durch das Verbinden wechselt der Agent zu beaufsichtigtem Claude Code. Bestätige erst, nachdem du in der Anthropic Console ein Ausgabenlimit festgelegt hast.|Khi kết nối, tác nhân sẽ chuyển sang Claude Code có giám sát. Chỉ xác nhận sau khi đặt giới hạn chi tiêu trong Anthropic Console.
anthropic|Claude API · Anthropic|Claude API · Anthropic
Import Claude Code JSON|Claude Code-JSON importieren|Nhập JSON từ Claude Code
Claude Code JSON|Claude Code-JSON|JSON từ Claude Code
Import draft|Entwurf importieren|Nhập bản nháp
Run Claude Code in your terminal with -p --output-format json. Paste one successful result below. Only draft text goes to review.|Führen Sie Claude Code im Terminal mit -p --output-format json aus. Fügen Sie unten ein erfolgreiches Ergebnis ein. Nur der Entwurfstext geht zur Prüfung.|Chạy Claude Code trong terminal với -p --output-format json. Dán một kết quả thành công bên dưới. Chỉ văn bản nháp được gửi để xét duyệt.
Anthropic receives the full input and bills your API account separately. Up to 1024 output tokens. The final cost is unknown.|Anthropic erhält die gesamte Eingabe und rechnet über Ihr API-Konto separat ab. Bis zu 1024 Ausgabetokens. Die endgültigen Kosten sind unbekannt.|Anthropic nhận toàn bộ dữ liệu đầu vào và tính phí riêng cho tài khoản API. Tối đa 1024 token đầu ra. Chưa biết chi phí cuối cùng.
In Windows Credential Manager, add a generic credential with this address and your Anthropic API key as the password.|Fügen Sie in der Windows-Anmeldeinformationsverwaltung eine generische Anmeldeinformation mit dieser Adresse und Ihrem Anthropic-API-Schlüssel als Kennwort hinzu.|Trong Windows Credential Manager, thêm thông tin xác thực chung với địa chỉ này và dùng khóa API Anthropic làm mật khẩu.
Use a Manual agent. Confirm only after setting a spending limit in the Anthropic Console.|Wählen Sie einen manuellen Agenten. Bestätigen Sie erst, nachdem Sie in der Anthropic Console ein Ausgabenlimit festgelegt haben.|Sử dụng tác nhân thủ công. Chỉ xác nhận sau khi đặt giới hạn chi tiêu trong Anthropic Console.
gemini|Gemini CLI|Gemini CLI
ollama|Ollama|Ollama
lm-studio|LM Studio|LM Studio
llama-cpp|llama.cpp|llama.cpp
vllm|vLLM|vLLM
markdown|Markdown-Datei|Tệp Markdown
json|JSON-Datei|Tệp JSON
invalid module size or encoding|Ungültige Modulgröße oder Kodierung|Kích thước hoặc mã hóa mô-đun không hợp lệ
invalid module encoding|Ungültige Modulkodierung|Mã hóa mô-đun không hợp lệ
module digest mismatch|Modulprüfsumme stimmt nicht überein|Mã kiểm tra mô-đun không khớp
invalid module|Ungültiges Modul|Mô-đun không hợp lệ
guest imports forbidden|Importe des Gastmoduls sind nicht zulässig|Mô-đun khách không được phép nhập hàm hoặc tài nguyên
missing_file|Programmdatei fehlt|Thiếu tệp chương trình
unsupported_file|Nicht unterstützte Programmdatei|Tệp chương trình không được hỗ trợ
Workspace handbook|Arbeitsbereichs-Handbuch|Sổ tay không gian làm việc
Background that every agent in this workspace receives with each run. It is context only and grants no permissions.|Hintergrundwissen, das jeder Agent in diesem Arbeitsbereich bei jedem Lauf erhält. Es dient nur als Kontext und erteilt keine Berechtigungen.|Thông tin nền mà mọi tác nhân trong không gian làm việc này nhận được ở mỗi lần chạy. Đây chỉ là ngữ cảnh và không cấp quyền nào.
Handbook text|Handbuchtext|Nội dung sổ tay
Size in bytes|Größe in Byte|Kích thước tính bằng byte
Local file|Lokale Datei|Tệp cục bộ
Insert outline|Gliederung einfügen|Chèn dàn ý
Reload from file|Aus Datei neu laden|Tải lại từ tệp
AGENTS.md is larger than the limit.|AGENTS.md überschreitet die zulässige Größe.|AGENTS.md vượt quá giới hạn kích thước.
AGENTS.md appears to contain a credential.|AGENTS.md enthält offenbar Zugangsdaten.|AGENTS.md có vẻ chứa thông tin xác thực.
AGENTS.md is not plain UTF-8 text.|AGENTS.md ist kein reiner UTF-8-Text.|AGENTS.md không phải là văn bản UTF-8 thuần.
AGENTS.md cannot be read as an ordinary file.|AGENTS.md lässt sich nicht als gewöhnliche Datei lesen.|Không thể đọc AGENTS.md như một tệp thông thường.
Agents cannot start runs until it is fixed. Saving here replaces the file and keeps the old one in the history folder.|Agenten können keine Läufe starten, bis das behoben ist. Beim Speichern hier wird die Datei ersetzt und die alte im Ordner history aufbewahrt.|Tác nhân không thể bắt đầu lần chạy cho đến khi lỗi này được khắc phục. Lưu tại đây sẽ thay thế tệp và giữ tệp cũ trong thư mục history.
The workspace handbook cannot be used. Keep AGENTS.md as plain text of at most 8 KiB with no credentials.|Das Arbeitsbereichs-Handbuch kann nicht verwendet werden. AGENTS.md muss reiner Text mit höchstens 8 KiB und ohne Zugangsdaten sein.|Không thể dùng sổ tay không gian làm việc. AGENTS.md phải là văn bản thuần, tối đa 8 KiB và không chứa thông tin xác thực.
Source repository (optional)|Quellcode-Repository (optional)|Kho mã nguồn (không bắt buộc)
Full path of a local Git repository. Every agent follows its committed AGENTS.md and CLAUDE.md before anything else.|Vollständiger Pfad eines lokalen Git-Repositorys. Jeder Agent befolgt vor allem anderen dessen eingecheckte AGENTS.md und CLAUDE.md.|Đường dẫn đầy đủ tới một kho Git cục bộ. Mọi tác nhân tuân theo AGENTS.md và CLAUDE.md đã commit trong kho trước mọi thứ khác.
Link repository|Repository verknüpfen|Liên kết kho mã
Remove link|Verknüpfung entfernen|Gỡ liên kết
Guides agents follow|Anleitungen für die Agenten|Hướng dẫn mà tác nhân tuân theo
None found|Keine gefunden|Không tìm thấy
The linked folder is not an available Git repository.|Der verknüpfte Ordner ist kein verfügbares Git-Repository.|Thư mục được liên kết không phải là kho Git khả dụng.
The repository has uncommitted changes in its agent guides.|Das Repository enthält nicht eingecheckte Änderungen an den Agentenanleitungen.|Kho mã có thay đổi chưa commit trong hướng dẫn cho tác nhân.
An agent guide in the repository appears to contain a credential.|Eine Agentenanleitung im Repository enthält offenbar Zugangsdaten.|Một tệp hướng dẫn trong kho mã có vẻ chứa thông tin xác thực.
The agent guides in the repository cannot be read.|Die Agentenanleitungen im Repository können nicht gelesen werden.|Không thể đọc hướng dẫn cho tác nhân trong kho mã.
Agents cannot start runs until it is fixed.|Agenten können keine Läufe starten, bis das behoben ist.|Tác nhân không thể bắt đầu lần chạy cho đến khi lỗi này được khắc phục.
The source repository cannot be used. Select the root of a local Git repository. Commit its AGENTS.md and CLAUDE.md files and keep them free of credentials.|Das Quellcode-Repository kann nicht verwendet werden. Wählen Sie das Stammverzeichnis eines lokalen Git-Repositorys. Checken Sie AGENTS.md und CLAUDE.md ein und halten Sie sie frei von Zugangsdaten.|Không thể dùng kho mã nguồn. Hãy chọn thư mục gốc của một kho Git cục bộ, commit AGENTS.md và CLAUDE.md và không để thông tin xác thực trong đó.
`
    .trim()
    .split("\n")
    .map((row) => {
      const [key, ...v] = row.split("|");
      return [key, v];
    }),
);
