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
