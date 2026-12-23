# Security

## What the app does on the network

It sends ordinary ARP requests, ICMP echo requests and name lookups, and only to private ranges (RFC 1918, 169.254/16, 100.64/10), at most 4096 addresses per scan and 500 new probes per second. Use it only on networks you own or are allowed to administer; some organisations treat any scan as an incident.

It does not spoof ARP, impersonate the gateway or intercept traffic, and contains no code to do so. Devices are blocked only by a router whose administrator signed in to it from the app, and only when the administrator sets a policy or turns on quarantine.

## Active probing

A full scan sends ARP and ICMP, and — when port scanning is on, which it is by default — tries to open a few well-known TCP ports and sends mDNS and NetBIOS name queries. All of this goes only to addresses on the network the user chose to scan, never to the public internet, and none of it needs administrator rights. Port scanning can be turned off in Settings. The app opens no listening sockets and holds no connection open; a port probe connects and closes at once.

## Router credentials

- Encrypted with Windows DPAPI for the current Windows account. Database backups contain only the encrypted form. They are never logged, exported or returned to the web view.
- Sent only to a private IPv4 address, without proxies or redirects.
- Routers use self-signed certificates, so the administrator approves the certificate fingerprint before entering a password. A different certificate later stops all communication.
- Plain HTTP is possible after a warning; the password is then readable on the network.
- Use a separate router account with only the rights it needs.

Actions are logged with the Windows account name. The log is not tamper-proof: whoever can write the database can change it.

## Privileges

Nothing needs administrator rights. The MSI installs for all users and asks for elevation; the NSIS installer is per user and does not.

## Boundaries

- The web view can call only the commands in `capabilities/main.json`. It has no shell, file system or HTTP permission.
- The backend runs no external programs.
- The save dialog is opened by the backend, so the web view never supplies a path.
- The content security policy allows local content only.
- SQL values are always bound parameters.
- Host names come from other machines: control characters are removed, React escapes them, and CSV cells that Excel would run as formulas are neutralised.

## Data

The database holds a device inventory in plain text, readable by your Windows account. The app sends nothing to the internet and has no telemetry. Reverse lookups go to the DNS server Windows is configured with. Treat exports and backups as confidential.

## Limits of detection

Alerts are indicators, not proof. ARP spoofing aimed only at another device is invisible from this computer. An attack already under way at the first scan becomes part of the baseline.
