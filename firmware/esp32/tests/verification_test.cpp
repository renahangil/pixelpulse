// SPDX-License-Identifier: GPL-3.0-only
#include "pp_serial_adapter.hpp"
#include <algorithm>
#include <cstdlib>
#include <iostream>
#include <fstream>
#include <iterator>
#include <string>

using namespace pixelpulse;
static unsigned checks = 0;
static void require(bool v, const char* label) {
  if (!v) { std::cerr << "FAIL: " << label << '\n'; std::exit(1); }
  ++checks;
}
static std::string feed(VerificationResponder& r, const std::string& s) {
  Reply reply;
  std::string result;
  for (unsigned char c : s) {
    if (r.feed(c, reply)) result.append(reply.bytes, reply.size);
  }
  return result;
}
struct MockUART {
  std::string input, output;
  std::size_t pos = 0;
  int capacity = 0;
  std::size_t write_limit = 7;
  int available() const { return static_cast<int>(input.size() - pos); }
  int read() { return pos < input.size() ? static_cast<unsigned char>(input[pos++]) : -1; }
  int availableForWrite() const { return capacity; }
  std::size_t write(const std::uint8_t* data, std::size_t n) {
    n = std::min(n, write_limit);
    output.append(reinterpret_cast<const char*>(data), n);
    return n;
  }
};
static std::string fixture(const char* path) {
  std::ifstream file(path, std::ios::binary);
  require(static_cast<bool>(file), "shared fixture is readable");
  return std::string(std::istreambuf_iterator<char>(file), {});
}
int main() {
  const std::string nonce = "00112233445566778899aabbccddeeff";
  const std::string hello = "PP1 {\"type\":\"hello\",\"version\":1,\"nonce\":\"" + nonce + "\"}";
  const std::string ack = "PP1 {\"type\":\"hello_ack\",\"version\":1,\"nonce\":\"" + nonce +
    "\",\"board\":\"esp32-4848s040c-ciy1\",\"device_id\":\"test-001\",\"firmware\":\"1.0.0\","
    "\"capabilities\":{\"width\":480,\"height\":480,\"touch\":true,\"brightness\":true}}\n";
  VerificationResponder responder("test-001", "1.0.0", true, true);
  require(feed(responder, fixture("protocol/v1/fixtures/hello.txt")) ==
    fixture("protocol/v1/fixtures/hello-ack.txt"), "shared host fixtures");
  require(feed(responder, hello).empty(), "no response before LF");
  require(feed(responder, "\n") == ack, "canonical wire fixture");
  require(feed(responder, hello + "\r\n") == ack, "CRLF");
  require(feed(responder, "PP1 { \"nonce\" : \"" + nonce + "\", \"version\": 1, \"type\": \"hello\" }\n") == ack, "reordered");
  require(feed(responder, "boot log\n" + hello + "\n") == ack, "interleaved boot log");
  require(feed(responder, hello + "\n" + hello + "\n") == ack + ack, "multiple frames");
  const std::string invalid[] = {
    "PP1 {}\n", "PP1 {\"type\":\"hello\",\"type\":\"hello\",\"nonce\":\"" + nonce + "\"}\n",
    "PP1 {\"type\":\"hello\",\"version\":2,\"nonce\":\"" + nonce + "\"}\n",
    "PP1 {\"type\":\"hello\",\"version\":1.0,\"nonce\":\"" + nonce + "\"}\n",
    "PP1 {\"type\":\"other\",\"version\":1,\"nonce\":\"" + nonce + "\"}\n",
    "PP1 {\"type\":\"hello\",\"version\":1,\"nonce\":\"" + nonce + " \"}\n",
    "PP1 {\"type\":\"hello\",\"version\":1,\"nonce\":\"A0112233445566778899aabbccddeeff\"}\n",
    "PP1 {\"type\":\"hello\",\"version\":1,\"nonce\":\"short\"}\n",
    hello + "x\n", hello.substr(0, hello.size()-1) + ",\"extra\":0}\n",
    "PP1 " + std::string(513, 'x') + "\n",
    std::string(900, 'x') + "\n",
    hello + std::string(1, '\0') + "\n"
  };
  for (const auto& frame : invalid) {
    require(feed(responder, frame).empty(), "invalid frame rejected");
    require(feed(responder, hello + "\n") == ack, "next frame recovers");
  }
  require(feed(responder, hello + std::string(512 - hello.size(), ' ') + "\n") == ack, "512 byte boundary");
  require(feed(responder, hello + std::string(513 - hello.size(), ' ') + "\n").empty(), "513 byte boundary");
  VerificationResponder bad("bad\"id", "1");
  require(feed(bad, hello + "\n").empty(), "invalid identity");
  const std::string oversized(65, 'a');
  VerificationResponder too_long(oversized.c_str(), "1");
  require(feed(too_long, hello + "\n").empty(), "identity length");
  VerificationResponder baseline("test-001", "1.0.0");
  const auto baseline_ack = feed(baseline, hello + "\n");
  require(baseline_ack.find("\"touch\":false,\"brightness\":false") != std::string::npos, "capabilities default false");
  SerialAdapter adapter("test-001", "1.0.0", true, true);
  MockUART uart;
  uart.input = std::string(600, 'x') + "\n" + hello + "\n" + hello + "\n";
  adapter.poll(uart);
  require(uart.pos == 256 && uart.output.empty(), "read budget");
  for (int i=0; i<5; ++i) adapter.poll(uart);
  require(uart.output.empty() && uart.available() > 0, "backpressure");
  uart.capacity = 13;
  for (int i=0; i<100; ++i) adapter.poll(uart);
  require(uart.output == ack + ack, "partial writes preserve frames");
  require(uart.available() == 0, "all input consumed");
  adapter.poll(uart);
  require(uart.output == ack + ack, "no unsolicited output");
  std::cout << checks << " firmware verification assertions passed\n";
}
