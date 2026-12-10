#include <gtest/gtest.h>
#include <wasmtime/types/memory.hh>

using namespace wasmtime;

TEST(MemoryType, Simple) {
  MemoryType ty = MemoryType::create(1).unwrap();
  EXPECT_EQ(ty->minimum(), 1);
  EXPECT_EQ(ty->maximum(), std::nullopt);
  EXPECT_FALSE(ty->is_64());
  EXPECT_FALSE(ty->is_shared());
  EXPECT_EQ(ty->page_size_log2(), 16);
  EXPECT_EQ(ty->page_size(), 1 << 16);
}

TEST(MemoryType, WithMax) {
  MemoryType ty = MemoryType::create(1, 2).unwrap();
  EXPECT_EQ(ty->minimum(), 1);
  EXPECT_EQ(ty->maximum(), 2);
  EXPECT_FALSE(ty->is_64());
  EXPECT_FALSE(ty->is_shared());
  EXPECT_EQ(ty->page_size_log2(), 16);
  EXPECT_EQ(ty->page_size(), 1 << 16);

  MemoryType other = MemoryType::create(3).unwrap();
  other = ty;
  EXPECT_EQ(other->minimum(), 1);
}

TEST(MemoryType, Invalid) {
  EXPECT_FALSE(MemoryType::create(2, 1));
  EXPECT_FALSE(MemoryType::create64(2, 1));
}

TEST(MemoryType, Mem64) {
  MemoryType ty = MemoryType::create64(1).unwrap();
  EXPECT_EQ(ty->minimum(), 1);
  EXPECT_EQ(ty->maximum(), std::nullopt);
  EXPECT_TRUE(ty->is_64());
  EXPECT_FALSE(ty->is_shared());
  EXPECT_EQ(ty->page_size_log2(), 16);
  EXPECT_EQ(ty->page_size(), 1 << 16);

  ty = MemoryType::create64(1, 2).unwrap();
  EXPECT_EQ(ty->minimum(), 1);
  EXPECT_EQ(ty->maximum(), 2);
  EXPECT_TRUE(ty->is_64());
  EXPECT_FALSE(ty->is_shared());
  EXPECT_EQ(ty->page_size_log2(), 16);
  EXPECT_EQ(ty->page_size(), 1 << 16);
}

TEST(MemoryType, Builder) {
  MemoryType ty = MemoryType::Builder().build().unwrap();
  EXPECT_EQ(ty->minimum(), 0);
  EXPECT_EQ(ty->maximum(), std::nullopt);
  EXPECT_FALSE(ty->is_64());
  EXPECT_FALSE(ty->is_shared());
  EXPECT_EQ(ty->page_size_log2(), 16);
  EXPECT_EQ(ty->page_size(), 1 << 16);

  ty = MemoryType::Builder()
           .maximum(4)
           .shared(true)
           .memory64(true)
           .build()
           .unwrap();
  EXPECT_EQ(ty->minimum(), 0);
  EXPECT_EQ(ty->maximum(), 4);
  EXPECT_TRUE(ty->is_64());
  EXPECT_TRUE(ty->is_shared());
  EXPECT_EQ(ty->page_size_log2(), 16);
  EXPECT_EQ(ty->page_size(), 1 << 16);

  ty = MemoryType::Builder()
           .minimum(5)
           .maximum(500)
           .shared(true)
           .memory64(false)
           .build()
           .unwrap();
  EXPECT_EQ(ty->minimum(), 5);
  EXPECT_EQ(ty->maximum(), 500);
  EXPECT_FALSE(ty->is_64());
  EXPECT_TRUE(ty->is_shared());
  EXPECT_EQ(ty->page_size_log2(), 16);
  EXPECT_EQ(ty->page_size(), 1 << 16);

  // 1-byte custom page size.
  ty = MemoryType::Builder()
           .minimum(1 << 16)
           .maximum(1 << 17)
           .page_size_log2(0)
           .build()
           .unwrap();
  EXPECT_EQ(ty->minimum(), 1 << 16);
  EXPECT_EQ(ty->maximum(), 1 << 17);
  EXPECT_FALSE(ty->is_64());
  EXPECT_FALSE(ty->is_shared());
  EXPECT_EQ(ty->page_size_log2(), 0);
  EXPECT_EQ(ty->page_size(), 1);

  // Invalid custom page size.
  EXPECT_FALSE(MemoryType::Builder().minimum(1).page_size_log2(4).build());
}
