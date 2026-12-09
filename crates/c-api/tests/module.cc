#include <wasmtime/module.hh>

#include <gtest/gtest.h>

#if defined(__unix__) || defined(__APPLE__)
#include <cerrno>
#include <cstdlib>
#include <fcntl.h>
#include <string>
#include <unistd.h>
#include <vector>
#endif

using namespace wasmtime;

TEST(Module, Simple) {
  Engine engine;
  Module m = Module::compile(engine, "(module)").unwrap();
  auto wasm = wat2wasm("(module)").unwrap();
  Module::compile(engine, wasm).unwrap();
  Module::validate(engine, wasm).unwrap();

  auto serialized = m.serialize().unwrap();
  Module::deserialize(engine, serialized).unwrap();
}

#if defined(__unix__) || defined(__APPLE__)
static int create_temp_fd(const uint8_t *data, size_t size) {
  const char *tmpdir = std::getenv("TMPDIR");
  std::string dir = (tmpdir != nullptr && tmpdir[0] != '\0') ? tmpdir : "/tmp";
  if (!dir.empty() && dir.back() == '/') {
    dir.pop_back();
  }
  std::string path = dir + "/wasmtime_deserialize_open_file_XXXXXX";
  std::vector<char> tmpl(path.begin(), path.end());
  tmpl.push_back('\0');

  int fd = mkstemp(tmpl.data());
  if (fd < 0) {
    return -1;
  }
  if (unlink(tmpl.data()) != 0) {
    close(fd);
    return -1;
  }

  size_t offset = 0;
  while (offset < size) {
    ssize_t written = write(fd, data + offset, size - offset);
    if (written <= 0) {
      if (written < 0 && errno == EINTR) {
        continue;
      }
      close(fd);
      return -1;
    }
    offset += static_cast<size_t>(written);
  }
  return fd;
}

TEST(Module, DeserializeOpenFile) {
  Engine engine;
  Module m = Module::compile(engine, "(module (func (export \"f\")))").unwrap();
  auto serialized = m.serialize().unwrap();

  // Negative file descriptors are rejected.
  EXPECT_FALSE(Module::deserialize_open_file(engine, -1));

  // Invalid contents return an error and still close the transferred fd.
  int bad_fd = create_temp_fd(nullptr, 0);
  ASSERT_GE(bad_fd, 0);
  EXPECT_FALSE(Module::deserialize_open_file(engine, bad_fd));
  EXPECT_EQ(fcntl(bad_fd, F_GETFD), -1);
  EXPECT_EQ(errno, EBADF);

  // Valid serialized bytes deserialize cleanly and close the fd on drop.
  int fd = create_temp_fd(serialized.data(), serialized.size());
  ASSERT_GE(fd, 0);
  {
    Module deserialized = Module::deserialize_open_file(engine, fd).unwrap();
    auto exports = deserialized.exports();
    ASSERT_EQ(exports.size(), 1u);
    EXPECT_EQ(exports.begin()->name(), "f");
  }
  EXPECT_EQ(fcntl(fd, F_GETFD), -1);
  EXPECT_EQ(errno, EBADF);
}
#endif // defined(__unix__) || defined(__APPLE__)
