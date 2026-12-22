cmake_minimum_required(VERSION 3.10)
project(ctl)
add_library(ctl SHARED src/ctl.c)
target_include_directories(ctl PUBLIC include)
