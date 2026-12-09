# Rustcraft's terrain shaders use GLSL ES 3.0. The raylib-sys opengl_es_30
# feature also links native GLdispatch, so select the backend in CMake here.
include("$ENV{EMSDK}/upstream/emscripten/cmake/Modules/Platform/Emscripten.cmake")
set(OPENGL_VERSION "ES 3.0" CACHE STRING "raylib graphics backend" FORCE)
