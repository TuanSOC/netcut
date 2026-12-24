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
- **ARP Cut** (kiểu NetCut): ngắt mạng một thiết bị bằng cách giả mạo bản ghi gateway qua Npcap. Cần Npcap và quyền administrator; gateway và chính máy này không bao giờ bị nhắm tới.
- **Nmap**: dò cổng và đoán hệ điều hành qua Nmap cài sẵn trên máy, chỉ với IP nội bộ.
- **Wake-on-LAN**: đánh thức thiết bị đang tắt bằng gói magic, có kiểm tra bằng ping.
- **Lịch tự động**: hẹn giờ cắt/chặn theo khung giờ hằng tuần.
- **Tự phân loại** thiết bị theo hãng (OUI) và **webhook** báo cảnh báo quan trọng ra Discord/Slack.
- **Hoạt động của thiết bị**: app/tên miền mỗi thiết bị truy vấn qua DNS, gán theo MAC (cần Npcap).
- **Lưu lượng**: của máy này tức thời và lịch sử; của từng thiết bị khi có API router.
- **Sơ đồ mạng**: đồ thị lực tương tác, kéo thả và phóng to; chỉ vẽ quan hệ đã xác minh.
- **Thông báo Windows** cho cảnh báo nghiêm trọng, và timeline số thiết bị trực tuyến theo thời gian.
- **Trải nghiệm desktop**: khay hệ thống, wizard lần đầu, tự cập nhật qua GitHub Releases.
- **Xuất**: CSV, báo cáo JSON, sao lưu cơ sở dữ liệu.

Các tính năng cốt lõi không cần quyền administrator; riêng ARP Cut cần Npcap và quyền administrator.

## Giới hạn

- Dò cổng là thăm dò chủ động (thử kết nối), chỉ chạy trên mạng bạn chọn quét và có thể tắt; không cần quyền quản trị. Đoán hệ điều hành chỉ là suy luận từ TTL.
- ARP Cut dựa trên giả mạo ARP, chỉ dùng trên mạng bạn được phép quản trị; cần Npcap và quyền administrator. App không đọc nội dung lưu lượng của thiết bị khác — chỉ thấy tên miền qua truy vấn DNS thường. Chặn qua router cần router được hỗ trợ và tài khoản quản trị; router nhà mạng thường không dùng được.
- Hoạt động theo app/tên miền chỉ thấy DNS không mã hóa; thiết bị dùng DoH/DoT sẽ không hiện. Khi hai thiết bị lần lượt dùng chung một IP, lượt truy vấn được gán theo MAC trong gói tin.
- Băng thông theo từng thiết bị cần API router (MikroTik, OpenWrt, UniFi); không có router được hỗ trợ thì phần này trống.
- Ba bộ kết nối router mới được kiểm thử với máy chủ giả lập, chưa thử trên thiết bị thật.
- Chặn theo MAC không ngăn được thiết bị tự đổi MAC, và không ngăn thiết bị nói chuyện với nhau trong cùng LAN.
- Lịch và thời hạn do ứng dụng thực thi, nên máy tính phải đang mở ứng dụng và ở trong mạng đó.
- Chỉ quét IPv4. Địa chỉ IPv6 lấy từ bộ nhớ đệm láng giềng của Windows nên có thể thiếu.
- Điện thoại dùng MAC ngẫu nhiên không tra được hãng, và có thể xuất hiện như thiết bị mới khi đổi MAC.
- Hostname chỉ có khi DNS, LLMNR hoặc NetBIOS trả lời; nhiều router gia đình không trả lời.
- Bộ kích sóng Wi-Fi có thể trả lời thay thiết bị phía sau, khi đó chúng hiện chung một dòng với độ tin cậy "Thấp".
- Bộ cài chưa ký số nên SmartScreen có thể cảnh báo. Tự cập nhật chỉ hoạt động khi có bản phát hành đã ký trên GitHub Releases.

## Cài đặt và chạy

Xem [BUILD.md](docs/BUILD.md) để tạo bộ cài và [DEVELOPMENT.md](docs/DEVELOPMENT.md) để chạy từ mã nguồn.

Dữ liệu nằm ở `%LOCALAPPDATA%\pro.lanmanager.desktop` (cơ sở dữ liệu và `logs`).

## Tài liệu

[Kiến trúc](docs/ARCHITECTURE.md) · [Phát triển](docs/DEVELOPMENT.md) · [Bảo mật](docs/SECURITY.md) · [Phần còn thiếu](docs/GAP_ANALYSIS.md) · [IPC API](docs/API.md) · [Đóng gói](docs/BUILD.md) · [Thay đổi](docs/CHANGELOG.md)

## Giấy phép

[MIT](LICENSE)
