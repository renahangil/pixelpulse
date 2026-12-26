# ESP32 verification core (F3.8)

This is a portable C++17 reference implementation for the CIY1 ESP32-4848S040C
profile, not a flashable firmware release. It is separated from the Windows
application and its Store package; no firmware tools or compilation are required
from a Windows end user. No third-party dependency was added.

- `include/pp_verification.hpp`: bounded byte-by-byte verification responder.
- `include/pp_serial_adapter.hpp`: Arduino-like UART polling wrapper; bounded
  read/write per call, one pending reply, partial-write handling, no flush.
- `tests/verification_test.cpp`: native executable with synthetic protocol
  cases, boundary and recovery tests and a mock UART with backpressure.

Use `g++ -std=c++17 -Wall -Wextra -Wpedantic -Werror -I firmware/esp32/include firmware/esp32/tests/verification_test.cpp -o verification_test`
and run the resulting executable, or use MSVC with equivalent warning settings.
These are host-native tests, not board validation.

The future board entry point must initialize the approved UART at 115200 8N1,
supply a stable local device ID and firmware version, and call
`SerialAdapter::poll(Serial)` from its existing loop. Only declare touch and
brightness when the respective features are initialized and supported.
The default is false for both. The model identifier and 480 x 480 geometry are
specific to the CIY1 profile; do not use this core to claim other board support.
The core does not initialize the LCD, touch controller, backlight or GPIO.

No pairing persistence, authentication, streaming, firmware installation,
physical latency, resource measurement or hardware interoperability is proven
here. The reply is self-reported. The production provisioning and physical
tests are separate approval gates; do not flash on the basis of this prototype.
