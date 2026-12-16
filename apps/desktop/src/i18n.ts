import { createContext, useContext } from "react";
export const languages = { en: "English", de: "Deutsch", vi: "Tiếng Việt" };
export type Language = keyof typeof languages;
export const Locale = createContext<Language>("en");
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
Connections|Verbindungen|Kết nối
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
Integer minor units. A configured limit blocks unpriced model calls.|Ganze Beträge in kleinster Währungseinheit. Ein Limit sperrt Aufrufe mit unbekannten Kosten.|Nhập số nguyên theo đơn vị tiền tệ nhỏ nhất. Hạn mức sẽ chặn yêu cầu chưa rõ giá.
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
Restrictions apply together. Allowing one scope cannot override another.|Alle Einschränkungen gelten gleichzeitig. Eine Freigabe hebt andere Beschränkungen nicht auf.|Các hạn chế được áp dụng đồng thời. Cho phép ở một phạm vi không thể ghi đè hạn chế ở phạm vi khác.
Draft offline|Offline entwerfen|Soạn nháp ngoại tuyến
Manual handoff|Manuelle Übergabe|Bàn giao thủ công
Scheduled runs|Geplante Läufe|Lượt chạy theo lịch
Shared memory|Gemeinsames Wissen|Bộ nhớ chung
Role memory|Rollenwissen|Bộ nhớ vai trò
Approve draft|Entwurf genehmigen|Duyệt bản nháp
Record delivery|Zustellung dokumentieren|Ghi nhận giao nhận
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
proposed|Vorgeschlagen|Đề xuất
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
Demo inclusion test|Textprüfung (Demo)|Kiểm tra nội dung mẫu
Input|Eingabe|Đầu vào
Expected text|Erwarteter Text|Nội dung mong đợi
Export|Exportieren|Xuất
Work|Aufgaben|Công việc
Inbox|Posteingang|Hộp thư
Organization|Organisation|Tổ chức
Agents|Agenten|Tác nhân
Skills|Fähigkeiten|Kỹ năng
Memory|Wissen|Bộ nhớ
Schedules|Zeitpläne|Lịch chạy
Workflows|Abläufe|Quy trình
Activity|Aktivität|Hoạt động
Settings|Einstellungen|Cài đặt
Outbox|Postausgang|Hộp thư đi
Overview|Übersicht|Tổng quan
Team|Team|Nhóm
Automation|Automatisierung|Tự động hóa
Workspace|Arbeitsbereich|Không gian
New workspace|Neuer Arbeitsbereich|Không gian mới
Create workspace|Arbeitsbereich erstellen|Tạo không gian
Choose a starting point|Vorlage wählen|Chọn mẫu bắt đầu
Everything stays on this device. Schedules start disabled.|Alle Daten bleiben auf diesem Gerät. Zeitpläne sind zunächst deaktiviert.|Dữ liệu nằm trên thiết bị này. Lịch chạy ban đầu bị tắt.
Blank|Leer|Trống
Start with just an owner.|Nur mit einem Inhaber starten.|Chỉ có chủ sở hữu.
Solo founder|Gründerteam|Nhà sáng lập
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
`
    .trim()
    .split("\n")
    .map((row) => {
      const [key, ...v] = row.split("|");
      return [key, v];
    }),
);
