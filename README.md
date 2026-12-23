# LAN Manager Pro

Ứng dụng Windows để kiểm kê thiết bị và giám sát mạng LAN mà bạn sở hữu hoặc được phép quản trị. Giao diện tiếng Việt và tiếng Anh, đổi bằng nút trên thanh tiêu đề.

*A Windows desktop app for device inventory and passive monitoring of LANs you own or administer. The interface is in Vietnamese and English.*

## Tính năng

- **Quét mạng**: ARP và ping song song, nhận ra cả thiết bị chặn ping. Có tiến độ, dừng giữa chừng, thử lại và giới hạn tốc độ.
- **Thiết bị**: IP, MAC, hostname, hãng, IPv6 đã biết. Đặt tên, loại, nhóm, tag, ghi chú, mức tin cậy; tìm, lọc, sắp xếp; lịch sử thay đổi.
- **Giám sát**: trực tuyến/ngoại tuyến có chống báo nhầm, đổi IP, thiết bị mới, thay đổi card mạng.
- **Cảnh báo**: MAC gateway thay đổi, trùng IP, một MAC nhận nhiều IP. Mỗi cảnh báo kèm bằng chứng.
- **Chi tiết thiết bị đầy đủ hơn**: dò cổng dịch vụ (bật sẵn, tắt được trong Cài đặt), lấy tên qua mDNS/NetBIOS khi DNS ngược không trả, đoán hệ điều hành theo TTL, thời lượng trực tuyến và biểu đồ độ trễ gần đây.
- **Kiểm soát truy cập qua router của bạn** (MikroTik, OpenWrt, UniFi): chặn/bỏ chặn một hoặc nhiều thiết bị, chặn tạm thời, cho truy cập có hạn, lịch hằng tuần, tự cách ly thiết bị mới, nhật ký và hoàn tác. Chỉ báo "Đã chặn" khi router xác nhận.
- **Lưu lượng của máy này**: tức thời và lịch sử tới 7 ngày.
- **Sơ đồ mạng**: chỉ vẽ quan hệ đã xác minh.
- **Xuất**: CSV, báo cáo JSON, sao lưu cơ sở dữ liệu.

Không cần quyền administrator.

## Giới hạn

- Dò cổng là thăm dò chủ động (thử kết nối), chỉ chạy trên mạng bạn chọn quét và có thể tắt; không cần quyền quản trị. Đoán hệ điều hành chỉ là suy luận từ TTL.
- Không giả mạo ARP và không đọc lưu lượng của thiết bị khác. Chặn thiết bị cần router được hỗ trợ và tài khoản quản trị; router nhà mạng thường không dùng được.
- Ba bộ kết nối router mới được kiểm thử với máy chủ giả lập, chưa thử trên thiết bị thật.
- Chặn theo MAC không ngăn được thiết bị tự đổi MAC, và không ngăn thiết bị nói chuyện với nhau trong cùng LAN.
- Lịch và thời hạn do ứng dụng thực thi, nên máy tính phải đang mở ứng dụng và ở trong mạng đó.
- Không có băng thông theo từng thiết bị hay tổng của router: cần API router hoặc nguồn được cấp quyền, chưa hỗ trợ.
- Chưa tích hợp Npcap.
- Chỉ quét IPv4. Địa chỉ IPv6 lấy từ bộ nhớ đệm láng giềng của Windows nên có thể thiếu.
- Điện thoại dùng MAC ngẫu nhiên không tra được hãng, và có thể xuất hiện như thiết bị mới khi đổi MAC.
- Hostname chỉ có khi DNS, LLMNR hoặc NetBIOS trả lời; nhiều router gia đình không trả lời.
- Bộ kích sóng Wi-Fi có thể trả lời thay thiết bị phía sau, khi đó chúng hiện chung một dòng với độ tin cậy "Thấp".
- Bộ cài chưa ký số nên SmartScreen có thể cảnh báo.

## Cài đặt và chạy

Xem [BUILD.md](docs/BUILD.md) để tạo bộ cài và [DEVELOPMENT.md](docs/DEVELOPMENT.md) để chạy từ mã nguồn.

Dữ liệu nằm ở `%LOCALAPPDATA%\pro.lanmanager.desktop` (cơ sở dữ liệu và `logs`).

## Tài liệu

[Kiến trúc](docs/ARCHITECTURE.md) · [Phát triển](docs/DEVELOPMENT.md) · [Bảo mật](docs/SECURITY.md) · [Phần còn thiếu](docs/GAP_ANALYSIS.md) · [IPC API](docs/API.md) · [Đóng gói](docs/BUILD.md) · [Thay đổi](docs/CHANGELOG.md)
