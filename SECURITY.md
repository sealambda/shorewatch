# Security

## Reporting

Please report vulnerabilities privately: on the repository's **Security** tab, choose **Report a vulnerability**.

Don't open a public issue.

Shorewatch is a prototype, not a certified distress device, but we still care about security reports:
a forged SOS or a silenced alarm can be a safety problem.

## In scope

- **Frame crypto and forgery:** AES-128-CTR encryption, the AES-CMAC check and replay protection ([spec 6.4–6.5](docs/spec/06-over-the-air-protocol-v0.md)).
- **The bootloader and image signing:** Ed25519-signed images and USB DFU ([spec 10.7](docs/spec/10-firmware-tag-and-modem.md)).
- **The station's web UI:** the dashboard and operator login ([spec 14](docs/spec/14-station-software.md)).
- The decoders of outside bytes: radio frames, the modem serial protocol, GNSS input.

## Known and accepted for v0

These are on purpose or already planned. Please don't report them again:

- **One shared key per operator.** Anyone holding a provisioned device can forge frames. v1 adds per-device keys ([spec 6.6](docs/spec/06-over-the-air-protocol-v0.md)).
- **The key sits in plain internal flash.** It can be read out of a lost tag. Access-port protection is switched on before units leave the lab ([spec 19](docs/spec/19-risks-limitations-and-open-questions.md), [spec 20.8](docs/spec/20-platform-evolution.md)).
- **Plain HTTP on the station's own WPA2 network.** A closed network has no certificate authority, so TLS would only add browser warnings ([spec 14](docs/spec/14-station-software.md)).
- **Public keys in the repository.** The bootloader's dev signing key (`rust/fw-boot/keys/dev.seed`) and the keys in `spec/test-vectors/` are public by design. Production builds refuse the dev key.
