// SPDX-License-Identifier: GPL-3.0-only
#include "pp_telemetry_adapter.hpp"
#include <algorithm>
#include <cstdlib>
#include <fstream>
#include <iostream>
#include <iterator>
#include <limits>
#include <string>
#include <vector>
using namespace pixelpulse;
static unsigned checks = 0;
static void require(bool value, const char* what) {
  if (!value) { std::cerr << "FAIL: " << what << '\n'; std::exit(1); }
  ++checks;
}
static std::string file(const char* path) {
  std::ifstream input(path, std::ios::binary);
  require(static_cast<bool>(input), "fixture readable");
  return std::string(std::istreambuf_iterator<char>(input), {});
}
static std::vector<std::string> lines(const std::string& text) {
  std::vector<std::string> out;
  std::size_t start = 0;
  while (start < text.size()) {
    const auto end = text.find('\n', start);
    require(end != std::string::npos, "fixture newline");
    out.push_back(text.substr(start, end - start + 1));
    start = end + 1;
  }
  return out;
}
static std::string feed(TelemetryResponder& r, const std::string& text, std::uint32_t now) {
  Reply reply;
  std::string out;
  for (unsigned char c : text)
    if (r.feed(c, now, reply)) out.append(reply.bytes, reply.size);
  return out;
}
static std::string replace(std::string s, const std::string& from, const std::string& to) {
  auto p = s.find(from);
  require(p != std::string::npos, "mutation source found");
  s.replace(p, from.size(), to);
  return s;
}
struct MockUART {
  std::string input, output;
  std::size_t pos = 0;
  int capacity = 0;
  std::size_t limit = 7;
  int available() const { return static_cast<int>(input.size() - pos); }
  int read() { return pos < input.size() ? static_cast<unsigned char>(input[pos++]) : -1; }
  int availableForWrite() const { return capacity; }
  std::size_t write(const std::uint8_t* data, std::size_t n) {
    n = std::min(n, limit);
    output.append(reinterpret_cast<const char*>(data), n);
    return n;
  }
};

int main() {
  const auto hello = file("protocol/v1/fixtures/hello.txt");
  const auto ack = file("protocol/v1/fixtures/hello-ack.txt");
  const auto v = lines(file("protocol/v1/fixtures/telemetry-v1.jsonl"));
  require(v.size() == 6, "six shared wire vectors");
  const auto& open = v[0]; const auto& ready = v[1]; const auto& live = v[2];
  const auto& paused = v[3]; const auto& unavailable = v[4]; const auto& stop = v[5];
  TelemetryResponder r("test-001", "1.0.0", true, true);
  auto negotiate = [&](std::uint32_t now) {
    require(feed(r, hello, now) == ack, "hello ack");
    require(feed(r, open, now) == ready, "ready exact");
  };
  require(r.status(0) == PresentationStatus::idle, "idle status");
  require(feed(r, open, 0).empty(), "no open without hello");
  require(feed(r, live, 0).empty() && r.presentation(0).state == TelemetryState::unavailable,
          "no data before consent/negotiation");
  negotiate(10);
  require(r.status(10) == PresentationStatus::waiting, "waiting status");
  require(feed(r, live, 11).empty(), "sample no acknowledgement");
  require(r.status(11) == PresentationStatus::live, "live status");
  auto x = r.presentation(12);
  require(x.state == TelemetryState::live && x.age_ms == 1 && x.age_available, "live age");
  require(x.metrics[0].available && x.metrics[0].value == 123 &&
          x.metrics[1].value == 456 && !x.metrics[2].available && x.metrics[3].value == 789,
          "exact four values and null");
  require(feed(r, paused, 20).empty(), "paused no acknowledgement");
  require(r.status(30) == PresentationStatus::paused, "paused status");
  x = r.presentation(30);
  require(x.state == TelemetryState::paused && x.age_ms == (std::numeric_limits<std::uint32_t>::max)(),
          "paused age saturates");
  require(feed(r, unavailable, 40).empty(), "unavailable no acknowledgement");
  require(r.status(40) == PresentationStatus::unavailable, "unavailable status");
  x = r.presentation(40);
  require(x.state == TelemetryState::unavailable && !x.age_available &&
          !x.metrics[0].available && !x.metrics[3].available, "unavailable clears data");
  require(feed(r, stop, 41).empty(), "stop no acknowledgement");
  require(r.status(41) == PresentationStatus::idle, "stop idle status");
  require(feed(r, live, 42).empty() && r.presentation(42).state == TelemetryState::unavailable,
          "stop clears session");

  // V2 is negotiated only by the exact new MAIN version; V1 remains unchanged.
  const auto open2 = replace(open, "\"telemetry_version\":1", "\"telemetry_version\":2");
  const auto ready2 = replace(ready, "\"telemetry_version\":1", "\"telemetry_version\":2");
  const auto live2 = std::string(R"(PP1 {"type":"telemetry_sample","version":1,"telemetry_version":2,"session":"00112233445566778899aabbccddeeff","seq":1,"state":"live","sample_age_ms":0,"cpu_pct":12,"ram_pct":13,"gpu_pct":null,"disk_pct":100,"gpu_kind":1,"disk_letter":68})") + "\n";
  TelemetryResponder v2("test-001", "0.3.1-main", true, true);
  auto negotiate2 = [&](std::uint32_t now) {
    require(!feed(v2, hello, now).empty(), "v2 hello");
    require(feed(v2, open2, now) == ready2, "v2 ready exact");
  };
  require(feed(r, hello, 50) == ack && feed(r, open2, 51).empty(), "legacy rejects v2");
  negotiate2(60);
  require(feed(v2, live2, 61).empty(), "v2 sample silent");
  const auto whole = v2.presentation(62);
  require(whole.metrics[0].value == 120 && whole.metrics[1].value == 130 &&
          !whole.metrics[2].available && whole.metrics[3].value == 1000 &&
          whole.gpu_integrated && whole.disk_letter == 'D' && whole.sequence == 1,
          "v2 canonical percent and bounded labels");
  feed(v2, live, 63);
  require(v2.status(63) == PresentationStatus::idle, "mixed version fails closed");
  negotiate2(70);
  feed(v2, replace(live2, "\"disk_letter\":68", "\"disk_letter\":97"), 71);
  require(v2.status(71) == PresentationStatus::idle, "invalid label fails closed");
  negotiate2(80);
  feed(v2, live2, 81);
  require(v2.status(10081) == PresentationStatus::stale, "v2 expiry");
  negotiate2(10100);
  feed(v2, live2, 10101);
  feed(v2, replace(stop, "\"telemetry_version\":1", "\"telemetry_version\":2"), 10102);
  require(v2.status(10102) == PresentationStatus::idle, "v2 stop");
  // Bound negotiated readiness, freshness (source plus residence), and receipt TTL.
  require(feed(r, hello, 100) == ack, "hello");
  require(feed(r, open, 3100).empty(), "negotiation timeout closes");
  negotiate(5000);
  const auto aged = replace(live, "\"sample_age_ms\":0", "\"sample_age_ms\":9999");
  feed(r, aged, 5001);
  require(r.presentation(5001).state == TelemetryState::live, "live at 9999");
  require(r.presentation(5002).state == TelemetryState::unavailable, "source age TTL");
  require(r.status(5002) == PresentationStatus::stale, "source expired status");
  feed(r, paused, 5010);
  require(r.presentation(15009).state == TelemetryState::paused, "paused before receipt TTL");
  require(r.presentation(15010).state == TelemetryState::unavailable, "paused receipt TTL");
  require(r.status(15010) == PresentationStatus::stale, "receipt expired status");
  feed(r, live, 15011);
  require(r.presentation(15011).state == TelemetryState::unavailable, "expired session cannot resume");
  const auto rollover = (std::numeric_limits<std::uint32_t>::max)() - 100;
  negotiate(rollover);
  feed(r, live, rollover);
  require(r.presentation(0).age_ms == 101, "millis rollover age");
  require(r.presentation(9900).state == TelemetryState::unavailable, "millis rollover expiry");

  // Valid zero and empty paused state; sequence gaps allowed, duplicate/reorder invalid.
  negotiate(20000);
  feed(r, replace(live, "\"cpu_pct_x10\":123", "\"cpu_pct_x10\":0"), 20001);
  require(r.presentation(20001).metrics[0].available &&
          r.presentation(20001).metrics[0].value == 0, "zero is valid");
  auto empty_pause = replace(unavailable, "\"state\":\"unavailable\"", "\"state\":\"paused\"");
  feed(r, empty_pause, 20002);
  require(r.presentation(20002).state == TelemetryState::paused &&
          !r.presentation(20002).age_available, "empty paused and sequence gap");
  feed(r, empty_pause, 20003);
  require(r.presentation(20003).state == TelemetryState::unavailable, "duplicate clears");
  negotiate(21000);
  feed(r, paused, 21001);
  feed(r, live, 21002);
  require(r.presentation(21002).state == TelemetryState::unavailable, "reorder clears");
  negotiate(22000);
  feed(r, replace(live, "\"seq\":1", "\"seq\":4294967295"), 22001);
  require(r.presentation(22001).state == TelemetryState::live, "maximum sequence accepted");
  feed(r, live, 22002);
  require(r.presentation(22002).state == TelemetryState::unavailable, "wrap rejected");

  const std::vector<std::string> invalid = {
    replace(live, "\"version\":1", "\"version\":2"),
    replace(live, "\"telemetry_version\":1", "\"telemetry_version\":2"),
    replace(live, "\"seq\":1", "\"seq\":0"),
    replace(live, "\"seq\":1", "\"seq\":01"),
    replace(live, "\"seq\":1", "\"seq\":4294967296"),
    replace(live, "\"seq\":1", "\"seq\":1.0"),
    replace(live, "\"seq\":1", "\"seq\":1,\"seq\":2"),
    replace(live, "\"cpu_pct_x10\":123", "\"cpu_pct_x10\":1001"),
    replace(live, "\"cpu_pct_x10\":123", "\"cpu_pct_x10\":-1"),
    replace(live, "\"sample_age_ms\":0", "\"sample_age_ms\":10000"),
    replace(live, "\"sample_age_ms\":0", "\"sample_age_ms\":null"),
    replace(live, "\"state\":\"live\"", "\"state\":\"unavailable\""),
    replace(live, "\"gpu_pct_x10\":null,", ""),
    replace(live, "00112233445566778899aabbccddeeff", "ffffffffffffffffffffffffffffffff"),
    replace(live, "{", "{ "),
    replace(live, "\"cpu_pct_x10\"", "\"cpu_pct_x1\\u0030\""),
    live.substr(0, live.size() - 2) + ",\"extra\":0}\n",
    "PP1 " + std::string(513, 'x') + "\n"
  };
  std::uint32_t now = 30000;
  for (const auto& bad : invalid) {
    negotiate(now);
    require(feed(r, bad, now).empty(), "invalid frame no reply");
    feed(r, live, now);
    require(r.presentation(now).state == TelemetryState::unavailable, "invalid terminates session");
    now += 10;
  }
  negotiate(now);
  feed(r, std::string(900, 'x') + "\n", now);
  auto crlf = live; crlf.insert(crlf.size() - 1, "\r");
  feed(r, crlf, now);
  require(r.presentation(now).state == TelemetryState::live, "logs and CRLF");
  feed(r, hello, now);
  require(r.presentation(now).state == TelemetryState::unavailable, "fresh hello clears presentation");
  require(feed(r, open, now) == ready, "fresh hello renegotiates");

  TelemetrySerialAdapter adapter("test-001", "1.0.0", true, true);
  MockUART uart;
  uart.input = std::string(600, 'x') + "\n" + hello + open + live;
  adapter.poll(uart, 1);
  require(uart.pos == 256, "read budget");
  for (int i = 0; i < 6; ++i) adapter.poll(uart, 1);
  require(uart.output.empty() && uart.available() > 0, "backpressure stops RX");
  uart.capacity = 13;
  for (int i = 0; i < 100; ++i) adapter.poll(uart, 2);
  require(uart.output == ack + ready, "short writes preserve exact replies");
  require(adapter.presentation(2).state == TelemetryState::live, "adapter accepts data after ready");
  adapter.poll(uart, 10002);
  require(adapter.presentation(10002).state == TelemetryState::unavailable, "adapter expiry without UART");
  TelemetrySerialAdapter stalled("test-001", "1.0.0", true, true);
  MockUART blocked;
  blocked.input = hello + open + live;
  stalled.poll(blocked, 0);
  stalled.poll(blocked, 3000);
  blocked.capacity = 128;
  for (int i = 0; i < 100; ++i) stalled.poll(blocked, 3001);
  require(blocked.output.empty() && stalled.presentation(3001).state == TelemetryState::unavailable,
          "stalled reply abandoned; no activation");
  std::cout << checks << " firmware telemetry assertions passed; receiver sizeof=" <<
    sizeof(TelemetryResponder) << " adapter sizeof=" << sizeof(TelemetrySerialAdapter) << '\n';
}
