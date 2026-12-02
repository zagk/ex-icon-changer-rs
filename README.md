# ex-icon-changer

Windows 파일 확장자별 아이콘을 바꿔주는 프로그램입니다. Rust + egui로 만들었습니다.

![Rust](https://img.shields.io/badge/Rust-1.85%2B-orange)
![Windows](https://img.shields.io/badge/Windows-10%20%7C%2011-blue)

## 기능

- **ICO 드래그 앤 드롭** — 창에 `.ico` 파일을 끌어다 놓으면 미리보기와 함께 인식
- **확장자별 아이콘 적용** — `rar` 입력 후 [적용] → `*.rar` 파일 아이콘 변경
- **현재 아이콘 미리보기** — 확장자를 입력하면 지금 Windows가 표시 중인 아이콘과 레지스트리 경로를 바로 보여줌
- **기본값 복원** — 특정 확장자를 Windows 기본 아이콘으로 되돌림
- **이미지 확장자 일괄 복원** — `.png .jpg .jpeg .jfif .bmp .gif .tif .tiff .webp .ico .heic .avif` 를 한 번에 기본값으로
- **탐색기 재시작 / 아이콘 캐시 삭제** — 변경이 바로 반영되지 않을 때 사용
- **관리자 권한 불필요** — `HKCU`(현재 사용자)에만 기록

## 동작 방식

Windows에서 탐색기는 `.ext` 자체보다 **기본 앱으로 연결된 ProgID**(예: `.rar` → `7-Zip.rar`)의 `DefaultIcon`을 우선 참조합니다.
그래서 이 프로그램은 두 곳에 동시에 기록합니다.

```
HKCU\Software\Classes\.ext\DefaultIcon
HKCU\Software\Classes\{ProgID}\DefaultIcon   ← 탐색기가 실제로 보는 곳
```

ProgID는 다음 순서로 찾습니다.

1. `HKCU\...\Explorer\FileExts\.ext\UserChoice` 의 `ProgId` (Win10+ 기본 앱)
2. `HKCU\Software\Classes\.ext` 기본값
3. `HKCR\.ext` 기본값

기본값 복원은 위 `DefaultIcon` 서브키를 삭제하는 방식이라 시스템 전역 설정은 건드리지 않습니다.
아이콘 파일은 `%APPDATA%\ex-icon-changer\icons\{ext}.ico` 로 복사해 두므로 원본을 지워도 유지됩니다.

## 빌드

```powershell
cargo build --release
```

결과물: `target\release\ex-icon-changer.exe` (콘솔 창 없이 실행되는 GUI 앱, exe에 아이콘 포함)

### 아이콘 재생성

`assets/icon.ico`(16~256 멀티사이즈)와 `assets/icon.png`는 다음 스크립트로 만듭니다.

```powershell
csc /out:assets\generate-icon.exe assets\generate-icon.cs
assets\generate-icon.exe assets
```

`build.rs`가 `assets/icon.ico`를 exe 리소스로 심고, 같은 파일을 창 아이콘으로도 사용합니다.

## 사용법

1. 실행
2. `.ico` 파일을 창 위쪽으로 드래그 (또는 [파일 선택...])
3. 확장자 입력란에 점 없이 입력 (`rar`, `zip`, `png` …)
4. [적용]
5. 아이콘이 바로 안 바뀌면 [탐색기 재시작] 또는 [아이콘 캐시 삭제 + 재시작]

## 알려진 제약

- 스토어 앱(사진/Photos 등)을 기본 앱으로 지정한 확장자는 패키지 아이콘을 쓰기 때문에 변경되지 않습니다. 클래식 데스크톱 프로그램을 기본 앱으로 지정하세요.
- ProgID에 `CLSID`가 등록된 경우(일부 이미지 형식에서 발생) 탐색기가 `DefaultIcon`을 무시할 수 있습니다. 이 프로그램은 `CLSID`를 건드리지 않습니다.
- Windows 전용입니다.

## 라이선스

MIT
