# TIL

Markdown으로 쓰는 간단한 Today I Learned 기록장.

- **[Keratine](https://github.com/benelog/keratine)** (Rattle 로 쓴 웹 프레임워크) + **HTMX** — 페이지 새로고침 없이 작성/수정/삭제
- **Turso (libSQL)** 저장소, 로컬은 SQLite 파일로 동일 코드 동작
- 읽기는 공개, 쓰기/수정/삭제는 단일 비밀번호 세션으로 보호
- **PWA** — 홈 화면에 설치 가능하고, 한 번 본 화면은 오프라인에서도 열림
- 배포 바이너리는 C 를 링크하지 않는 정적 실행 파일 (2.4MB, 9.6MB distroless 이미지)이고,
  Rattle 컴파일러가 **메모리 안전을 증명**합니다

> 2026-12-20 이전에는 Go(표준 `net/http`)로 작성돼 있었습니다. 라우트, 화면, 세션 쿠키 형식,
> DB 스키마는 그대로라서 Go 버전이 발급한 세션과 저장한 글이 그대로 이어집니다.

## 구조

Rattle 에는 패키지 저장소가 없어서 프로그램은 Bazel 모듈이고, Keratine 도 Bazel 모듈로 가져옵니다
(`MODULE.bazel`). 마크다운 렌더러는 [rattle-mark](https://github.com/benelog/rattle-mark) 모듈로 가져옵니다.

| 경로 | crate | 내용 |
| --- | --- | --- |
| `src/`, `templates/` | `til`, `til_local` | 라우트, 인증, 로그인 제한, 저장소, 화면 템플릿(`kera-template`) |
| `static/` | `til_static` | 바이너리에 넣는 정적 파일. Keratine 의 `embedded_files` 가 빌드할 때 gzip 사본과 함께 crate 로 만든다 |

처음 Keratine 으로 옮길 때 이 저장소에 두었던 libSQL 드라이버, gzip 압축기, 정적 파일을 넣는 빌드 단계는
Keratine 으로 옮겨 가서(`keratine-libsql`, `kera-gzip`·`keratine-gzip`, `kera-embed`·`keratine-static`) 그쪽을 씁니다.
시각 계산도 `kera-time` 을 쓰고, `src/clock.rs` 에는 저장 형식과 시간대 이름 처리만 남았습니다.

바이너리는 두 가지입니다.

- **`//:til`** — 배포용. libSQL 드라이버만 들어 있어 C 가 없고, 증명 판정(verdict)에 가정이 없습니다.
- **`//:til_local`** — 로컬 개발과 테스트용. SQLite(C)를 함께 링크해서 `til.db` 파일로 돕니다.
  판정은 SQLite 의 C 함수가 안전하다는 가정 위에 섭니다.

## 로컬 실행

x86-64 Linux(AVX2)와 [Rattle](https://github.com/anthropics/rattle) 체크아웃이 필요합니다. Rattle 은
릴리스가 없어 컴파일러를 소스에서 부트스트랩해야 하고(`cd rattle/rattle && ./bootstrap.sh`, 몇 시간),
그 경로를 git 에 올리지 않는 `user.bazelrc` 에 적습니다.

```bash
echo 'common --override_module=rattle=/path/to/rattle/rattle' > user.bazelrc

cp .env.example .env          # TIL_PASSWORD 만 채우면 됨
export $(grep -v '^#' .env | xargs)
export INSECURE_COOKIES=1     # http://localhost 에서 쿠키를 쓰기 위해
export SQLITE_PATH=$PWD/til.db
bazel run //:til_local        # http://localhost:8080
bazel test //...              # 증명 + 테스트
```

`TURSO_DATABASE_URL` 을 비워두면 `//:til_local` 은 로컬 SQLite 파일을 씁니다. `bazel run` 은 실행
파일의 runfiles 디렉터리에서 돌므로 `SQLITE_PATH` 는 절대 경로로 줍니다. 이 저장소에서 처음
빌드하면 Rattle 표준 라이브러리까지 증명하느라 8코어에서 17분쯤 걸리고, 그 뒤로는 바뀐 crate 만
다시 증명합니다.

## 저장소

Turso(libSQL)를 씁니다. `libsql://` 스킴은 웹소켓으로 붙지만, 드라이버(`keratine-libsql`)가 이를
`https://` 로 바꿔 **요청 단위 HTTP**(Hrana over HTTP, `POST /v2/pipeline`)로 접속합니다.
인스턴스가 자주 뜨고 지는 환경에서 커넥션 풀을 새로 맺을 필요가 없기 때문입니다. TLS 1.3
(`kera-tls`)부터 HTTP 클라이언트(`keratine-client`), JSON(`kera-json`)까지 전부 Rattle 이라
C 라이브러리가 필요 없습니다.

드라이버는 원래 이 저장소에서 `til_libsql` 로 만들었고 Keratine 의 `keratine-libsql` 로 옮겨 갔습니다.
실제 서버로 하는 검증(`live_check`)도 Keratine 저장소에 있습니다.

- **Turso 는 4~5초 쉰 연결을 끊습니다**(2026-12-20 측정). 그래서 드라이버는 3초 넘게 쉰 연결을
  다시 쓰지 않고 새로 맺습니다. 끊긴 연결에 쓰기를 보내면 서버가 실행했는지 알 수 없어 다시
  보낼 수 없기 때문입니다. SELECT 는 한 번 더 보냅니다.
- 새 연결은 TLS 핸드셰이크에서 RSA 서명 3개를 검증하는데, 이 비용이 Go 보다 큽니다. 수치는
  아래 "Go 버전과의 응답 시간 비교"에 있습니다.
- 읽기 전용 트랜잭션은 드라이버가 거부합니다. 서버가 `BEGIN TRANSACTION READONLY` 를 받고도 그
  안의 쓰기를 실행하기 때문입니다. 이 앱은 트랜잭션을 쓰지 않습니다.

**DB는 앱과 같은 리전에 둡니다.** 그룹 `tokyo`(`aws-ap-northeast-1`)의 `til-tokyo` 를 씁니다.
페이지 한 장이 쿼리 한 번이라 DB 왕복이 응답 시간을 그대로 지배합니다. 한국에서 같은 조건으로
재보면(Go 버전 때 측정):

| DB 위치 | `GET /` |
| --- | --- |
| `aws-us-east-2` (오하이오) | 197~220ms |
| `aws-ap-northeast-1` (도쿄) | **38~45ms** |

## 배포

배포처는 **Google Cloud Run**(`asia-northeast1`, 도쿄)이고, 저장소는 **Turso**
(`aws-ap-northeast-1`, 도쿄), 도메인은 **Cloud Run 커스텀 도메인 매핑**으로 직접 붙입니다.
개인 앱 트래픽은 Cloud Run 무료 한도(월 2M 요청 / 360,000 GiB-초) 안에서 끝나 실질 비용은 $0 입니다.

> 2026-08-22 이전에는 서울 서비스(`til`, `asia-northeast3`) + Netlify 프록시 구성이었습니다.
> 서울 리전은 Cloud Run 직접 도메인 매핑을 지원하지 않아 프록시가 필요했는데, 측정 결과
> 프록시가 응답 시간의 상당 부분을 차지해 도쿄 서비스 + 직접 매핑으로 옮겼습니다.
> 서울 서비스와 Netlify 프록시 설정(`netlify.toml`, `proxy/`)은 롤백 경로로 남겨 뒀다가 2026-12-21 에
> 정리했습니다. 서울 리전의 이미지 저장소와 소스 버킷도 함께 지웠습니다.

> 앞서 Back4app Containers 무료 티어를 썼다가 접었습니다. 임시 URL이 30~60분 뒤
> 만료되면서 배포가 통째로 파괴되어 상시 운영이 불가능했습니다. 아래 "다른 배포처를
> 검토했다면" 참고.

### 1. Turso 데이터베이스

```bash
turso auth login
./setup-db.sh          # DB 생성 후 접속 정보를 .env.deploy 에 기록
```

### 2. Cloud Run

```bash
gcloud auth login
gcloud config set project <project>
gcloud billing projects link <project> --billing-account=<ACCOUNT_ID>   # 무료 한도만 써도 필수
gcloud services enable run.googleapis.com cloudbuild.googleapis.com artifactregistry.googleapis.com
```

첫 배포는 **`PERMISSION_DENIED` 로 죽습니다.** Google이 기본 컴퓨트 서비스 계정의 빌드
권한을 걷어낸 뒤 새 프로젝트에서 나는 증상입니다. 한 번만 부여하면 됩니다:

```bash
gcloud projects add-iam-policy-binding <project> \
  --member=serviceAccount:<projectNumber>-compute@developer.gserviceaccount.com \
  --role=roles/cloudbuild.builds.builder
```

서비스를 처음 만들 때는 환경변수를 `.env.deploy` 의 값에 `TIL_PASSWORD` 를 더해 YAML 한 장으로
넘깁니다 (커맨드라인에 토큰이 남지 않게):

```bash
cat > /tmp/run-env.yaml <<EOF
TURSO_DATABASE_URL: "..."
TURSO_AUTH_TOKEN: "..."
TIL_PASSWORD: "..."
SESSION_SECRET: "..."   # openssl rand -base64 32
TZ: "Asia/Seoul"
EOF

./scripts/deploy.sh --allow-unauthenticated --env-vars-file /tmp/run-env.yaml
```

**환경변수는 서비스에 남으므로 다음 배포부터는** `./scripts/deploy.sh` 만 하면 됩니다.

> 토큰을 붙여넣을 때 앞뒤에 `=` 나 공백이 섞이지 않도록 주의하세요. 값이 잘못되면
> 시작 로그에 `the libSQL server answered 401` 이 남고 컨테이너가 뜨지 않습니다.
> `turso db destroy` 후 재생성하면 **이전 토큰은 모두 무효**가 되므로 다시 발급해야 합니다.

### 3. 배포는 로컬에서 (`scripts/deploy.sh`)

```bash
./scripts/deploy.sh                               # 증명 + 테스트 → 빌드 → til-tokyo 에 배포
./scripts/deploy.sh --no-traffic --tag canary     # 트래픽 없이 올려 태그 URL 로 먼저 확인
gcloud run services update-traffic til-tokyo --to-latest --region asia-northeast1   # 그 뒤 트래픽 전환
```

Go 버전은 `main` 에 푸시하면 GitHub Actions 가 `gcloud run deploy --source .` 로 Cloud Build 안에서
빌드했습니다. **지금은 그럴 수 없습니다.** Rattle 컴파일러는 릴리스가 없고 부트스트랩에 몇 시간이
걸려서 Cloud Build 나 Actions 러너 안에서 만들 수 없기 때문입니다. 그래서 `scripts/deploy.sh` 가
이 머신에서 `bazel test //...` 로 증명과 테스트를 돌리고, `//:til` 을 빌드해 `dist/til` 에 둔 다음,
그 바이너리와 `Dockerfile` 만 Cloud Build 로 올려 보냅니다(`.gcloudignore`). 자동 배포 워크플로
(`.github/workflows/deploy.yml`)와 그 설정 스크립트(`scripts/setup-gh-deploy.sh`)는 지웠습니다.
GCP 쪽에 만들어 둔 Workload Identity 풀과 `github-deployer` 서비스 계정은 그대로 남아 있습니다.

- **실행 환경은 gen2 여야 합니다.** gen1(gVisor)에서는 Rattle 표준 라이브러리의 DNS 조회가
  `no name server answered` 로 실패해 Turso 호스트를 찾지 못하고 컨테이너가 뜨지 않습니다.
  스크립트가 `--execution-environment gen2` 를 넘깁니다. 원인은 std 의 `recvfrom` 래퍼가 여섯 번째 인자를
  비워 두는 것이고(Keratine `notes/decisions/client.md` 의 "Names on Cloud Run's first generation (#49)"),
  2026-12-21 Keratine `6ace08d` 로 올린 뒤 gen1 리비전을 다시 올려 봤을 때도 같은 오류로 뜨지 않았습니다.
- 이미지는 `gcr.io/distroless/static-debian12` 에 바이너리 하나입니다. 이 이미지의 CA 번들
  (`/etc/ssl/certs/ca-certificates.crt`)로 Turso 의 인증서를 검증합니다.
- 컨테이너는 `SIGTERM` 을 받으면 Keratine 의 `stop_on` 으로 포트를 닫고, 처리 중인 요청을 5초 안에 마친 뒤
  `TIL 서버 종료: N ms` 를 남기고 끝납니다. Cloud Run 은 신호 뒤에 새 요청을 보내지 않으므로 drain 은 두지 않습니다.
- 롤백은 `gcloud run services update-traffic til-tokyo --to-revisions <리비전>=100 --region asia-northeast1`
  입니다. 마지막 Go 리비전은 `til-tokyo-00006-g49` 입니다.

#### Go 버전과의 비교

**응답 시간.** 한국의 같은 머신에서 두 리비전을 번갈아 직접 호출해 잰 `GET /` 전체 응답 시간입니다.
Go 는 마지막 Go 리비전 `til-tokyo-00006-g49`(gen1), Keratine 은 gen2 실행 환경입니다.

| 조건 | Go | Keratine |
| --- | --- | --- |
| Turso 연결을 다시 쓰는 요청 (2026-12-21, O3, 10회 중앙값) | 103.0ms | 97.7ms |
| Turso 연결을 새로 맺는 요청 (2026-12-21, O3, 6초 쉰 뒤 6회 중앙값) | 112.3ms | 118.0ms |
| 위와 같은 조건 (2026-12-20, dev 빌드, 5회) | 112~154ms, 중앙값 119ms | 151~317ms, 중앙값 167ms |
| 인스턴스가 내려간 뒤 첫 요청 (2026-12-21, O3, 20분 쉰 뒤 3회 중앙값) | 0.92s (0.69~1.12s) | 0.48s (0.39~0.58s) |
| 인스턴스 생성부터 서버 시작 로그까지 (같은 3회, Cloud Run 로그) | 0.36~0.73s | 0.11~0.24s |

응답 시간은 네트워크와 Turso 왕복이 정해서 두 구현이 같습니다. 2026-12-20 에는 Turso 연결을 새로
맺을 때 Keratine 이 약 45ms 느렸는데, 2026-12-21 측정에서는 그 차이가 잡음 범위로 줄었습니다(6회라
확정하려면 더 재야 합니다). 새 연결의 비용은 TLS 핸드셰이크입니다. Turso 의 인증서 체인이 전부
RSA-2048 이라 핸드셰이크마다 RSA 서명 3개를 검증하고, Turso 가 4~5초 쉰 연결을 끊으므로 방문이 뜸한
이 앱에서는 대부분의 페이지 요청이 이 비용을 냅니다.

콜드 스타트는 3회 모두 Keratine 이 빨랐습니다. Keratine 은 시작 로그를 남기기 전에 Turso 에 접속해
스키마 확인까지 마치는데도 기동이 0.1~0.24초입니다. 다만 Go 는 gen1, Keratine 은 gen2 라 실행 환경 차이가
얼마나 섞였는지는 이 측정으로 가를 수 없습니다(Keratine 은 gen1 에서 뜨지 않습니다).

**서버 자원.** 2026-12-21, 두 바이너리를 같은 로컬 sqld(`ghcr.io/tursodatabase/libsql-server`)에 붙이고
글 20건(약 16KB 페이지)을 넣은 뒤, 4개 연결로 2,000번씩 요청하며 서버 프로세스의 CPU 시간을 쟀습니다.
요청 로그는 운영처럼 둘 다 남겼고, 3회 측정 범위입니다.

| 측정 | Go | Keratine O3 |
| --- | --- | --- |
| `GET /` 요청당 서버 CPU | 6,360~6,490µs | 660~665µs |
| `GET /`, gzip 응답 | 6,235~6,325µs | 980~990µs |
| `/static/htmx.min.js`, gzip 응답 | 2,015~2,030µs | 40~45µs |
| `/health` | 115~120µs | 65~90µs |
| 측정 뒤 RSS | 35~36MB | 6~7MB |
| 실행 파일 | 26.4MB | 2.6MB |

Go 버전은 정적 파일을 요청마다 gzip 으로 압축하고, 마크다운을 goldmark 로 HTML 로 만든 뒤 bluemonday 로
한 번 더 걸러서, 같은 화면에 CPU 를 열 배쯤 씁니다. Keratine 버전은 정적 파일의 gzip 사본을 빌드할 때
만들어 두고, rattle-mark 가 처음부터 안전한 HTML 만 쓰므로 거르는 단계가 없습니다.

#### 배포 빌드는 O3

Keratine 이 권하는 대로 배포 바이너리는 `bazel build --config=release //:til` 로 만든 O3 빌드입니다
(`scripts/deploy.sh`). `bazel build`, `bazel run`, `bazel test` 는 그대로 dev 빌드라서, 증명된 crate 를
함께 쓰고 바이너리의 마지막 단계만 O3 로 다시 컴파일합니다.

2026-12-21 에 두 빌드를 비교했습니다.

| 측정 | dev | O3 |
| --- | --- | --- |
| 로컬 sqld 에 붙여 `GET /` (글 20건) 요청당 서버 CPU 시간 | 910~950µs | 640~645µs |
| 같은 조건, gzip 응답 | 1,305~1,310µs | 955~970µs |
| Cloud Run `GET /`, 연결을 다시 쓰는 요청 (10회 중앙값) | 99.9ms | 99.8ms |
| Cloud Run `GET /`, 6초 쉰 뒤 (6회 중앙값) | 119ms | 125ms |

서버 CPU 는 30% 쯤 줄지만 응답 시간은 네트워크와 Turso 왕복이 정해서 차이가 보이지 않습니다.

### 4. til.benelog.net 연결

Cloud Run의 커스텀 도메인 매핑으로 직접 붙입니다. 먼저 Google Search Console에서
`benelog.net` 소유권을 확인해야 하고, 매핑은 도쿄(`asia-northeast1`)처럼 이 기능을
지원하는 리전에서만 만들 수 있습니다.

```bash
gcloud beta run domain-mappings create \
  --domain=til.benelog.net --service=til-tokyo \
  --region=asia-northeast1 --project=benelog
```

그 다음 DNS(Netlify가 `benelog.net` zone을 관리)에 매핑이 안내한 레코드 하나를 둡니다.

```
til  CNAME  ghs.googlehosted.com.
```

같은 이름의 `NETLIFY` / `NETLIFYv6` 레코드가 있으면 먼저 지워야 합니다. CNAME은 같은
이름의 다른 레코드와 공존할 수 없습니다. 관리형 인증서는 DNS가 `ghs.googlehosted.com.`
을 가리킨 뒤에야 발급되고, 그동안 해당 호스트는 TLS 오류를 냅니다. 실제 전환에서는
1시간 이내에 발급됐지만 Google 안내상 최대 24시간이 걸릴 수 있습니다.

> ⚠️ Cloud Run 직접 도메인 매핑은 **Preview 기능**이고 Google도 프로덕션 사용을
> 권장하지 않습니다. 개인 앱이라 응답 시간을 우선해 감수한 선택입니다.

#### 예전 Netlify 프록시 경로와의 비교

> 2026-08-22 한국의 같은 머신에서 워밍업 1회 후 20회씩 교차 측정한 전체 응답 시간
> 중앙값입니다.
>
> | 경로 | 전체 중앙값 | TCP 중앙값 |
> | --- | --- | --- |
> | 서울 `run.app` 직접 호출 | 99.7ms | 6.1ms |
> | 도쿄 `run.app` 직접 호출 | 98.8ms | 6.0ms |
> | 도쿄 서비스 + Cloud Run 도메인 매핑 (CNAME → `ghs.googlehosted.com.`) | 284.1ms | 62.9ms |
> | 서울 서비스 + Netlify 프록시 (당시 운영 경로) | 347.1ms | 71.7ms |
>
> 도메인 매핑 경로가 Netlify 경로보다 63.0ms 빨랐지만 `run.app` 수준으로 짧아지지는 않습니다.
> 커스텀 도메인 진입 경로 자체가 같은 서비스의 `run.app`보다 185.3ms를 더합니다.
>
> 전환(2026-08-22 20:22 KST) 직후 같은 방식으로 다시 재면 이렇습니다.
>
> | 경로 | 전체 중앙값 | TCP 중앙값 |
> | --- | --- | --- |
> | 도쿄 `run.app` 직접 호출 | 98.5ms | 5.7ms |
> | 도쿄 서비스 + Cloud Run 도메인 매핑 (전환 후 운영 경로) | 224.2ms | 54.2ms |

#### 응답 압축

Cloud Run 앞단의 Google Frontend 는 컨테이너 응답을 대신 압축해주지 않습니다.
Netlify 프록시를 쓸 때는 Netlify 가 Brotli 를 자동으로 걸어줬는데, 직접 매핑으로
바꾸면서 그게 사라졌습니다. 한국으로 나가는 전송에는 무료 구간이 없어서 앱이 직접 gzip 을
겁니다(`keratine_gzip::filter` 를 `after` 필터로 등록).

| 응답 | 원본 | gzip (`kera-gzip`) | Go `compress/gzip` |
| --- | --- | --- | --- |
| `/static/htmx.min.js` | 50,917 B | 16,377 B | 16,435 B |
| `/static/style.css` | 4,606 B | 1,600 B | |

정적 파일은 빌드할 때 압축해 두고(`embedded_files(gzip = True)`, 줄어드는 파일만), 페이지는 응답마다
압축합니다. 정적 파일에는 `ETag` 가 붙어서 브라우저가 가진 파일이면 304 로 답합니다. 페이지 응답 중
이미 `Content-Encoding` 이 붙은 것, PNG 같은 압축 완료 형식, 512 B 미만이거나 압축해도 줄지 않는
응답은 건드리지 않습니다. 앞단에 프록시를
다시 끼우더라도 프록시는 이미 인코딩된 응답을 다시 압축하지 않으므로 이중 압축이 되지 않습니다.

### 다른 배포처를 검토했다면

아래는 Go 로 작성했던 때의 검토입니다.

- **Netlify Functions (Go)**: Go 함수는 Lambda 호환 모드로만 작성 가능한데, 이 모드는
  **2027년 7월 1일부로 배포가 거부**됩니다. 이주 경로인 `@netlify/aws-lambda-compat` 은
  JS 전용이라 Go 에는 대안이 없습니다.
- **Back4app Containers**: 카드 없이 Dockerfile 배포가 되고 콜드스타트도 없어서 잠깐
  띄워 보여주기엔 좋습니다. 다만 무료 플랜의 주소가 임시라 만료되면 배포가 통째로
  파괴됩니다. 실제 로그:

  ```
  2026-08-21T23:59:20Z  SYSTEM  DEPLOYMENT READY
  2026-08-22T00:27:12Z  SYSTEM  The Back4app custom domain has expired for free plan
  2026-08-22T00:27:12Z  SYSTEM  COOLING DOWN...
  2026-08-22T00:28:12Z  SYSTEM  DEPLOYMENT DESTROYED
  ```

  만료된 `til-xxxxxxxx.b4a.run` 은 존재한 적 없는 서브도메인과 **똑같은** `404 not found`
  를 돌려줘서 컨테이너 장애(502/503)와 구별되지 않습니다. 재배포하면 접미사가 바뀌어
  `proxy/_redirects` 도 매번 고쳐야 합니다. 영구 URL은 $5/월부터.
- **Google Cloud Run**: 무료 한도만 쓰더라도 **열려 있는 결제 계정 연결이 필수**입니다.
  (지금은 결제 계정을 연결해 이쪽을 씁니다. 사용량은 무료 한도 안입니다.)
- **Northflank**: 무료 티어라도 리소스 생성 시 **카드 등록을 요구**합니다. 무료 리전도
  us-central 과 europe-west 뿐입니다.

## 인증

계정 구분 없이 `TIL_PASSWORD` 하나로 쓰기 권한을 얻고, 세션은 서버에 아무것도
저장하지 않는 서명 쿠키(`til_session`) 한 장으로 유지합니다. 값은
`만료시각.HMAC-SHA256(키, 에폭+만료시각)` 이고 `HttpOnly` + `Secure` +
`SameSite=Lax` 로 나갑니다. 변경 작업이 전부 POST/PUT/DELETE 라서 `SameSite=Lax`
만으로 CSRF 가 막히므로 별도 토큰은 두지 않았습니다.

**`SESSION_SECRET` 을 반드시 채우세요.** 비워두면 서명 키를 비밀번호에서
파생하는데(`SHA256("til-session\0" + 비밀번호)`), 쿠키에는 만료시각이 평문으로
들어 있어서 쿠키 한 장만 새어나가도 후보 비밀번호마다 해시 두 번으로 정답 여부를
확인할 수 있습니다. 솔트도 스트레칭도 없어 GPU 대입에 그대로 노출되므로, "세션
탈취"로 끝날 사고가 "비밀번호 유출"로 번집니다. 비어 있으면 시작할 때 경고 로그를
남깁니다.

**세션 회수**는 `SESSION_EPOCH` 로 합니다. 에폭이 서명 대상에 들어가므로 값을
올려 재배포하면 이미 나간 쿠키가 한 번에 무효가 됩니다. `Revoke`(로그아웃)는
브라우저 쿠키만 지울 뿐이라, 쿠키가 유출됐다면 이쪽을 써야 합니다.

**온라인 대입**은 IP 당 토큰 버킷으로 막습니다(`src/ratelimit.rs`). 연속 5회까지
허용하고 20초에 한 번씩 회복하며, 실패 응답은 0.5초 늦춰 나갑니다. 예산이 떨어지면
`429` 와 `Retry-After` 를 돌려줍니다. 버킷 키로 쓰는 IP 는 `X-Forwarded-For` 의
**마지막** 항목입니다. Google Frontend 가 원래 헤더 뒤에 실제 커넥션 IP 를
덧붙이므로, 클라이언트가 헤더를 위조해도 마지막 항목만은 진짜 주소입니다.

로그인 상태에 따라 내용이 달라지는 응답에는 `Cache-Control: no-store` 와
`Vary: Cookie` 를 붙입니다. 지금은 Cloud Run 에 직접 붙어 있어 앞단 공유 캐시가
없지만, 앞단에 프록시를 다시 두게 되면 그 캐시가 끼어들 수 있습니다.

## 환경변수

| 이름 | 필수 | 설명 |
| --- | --- | --- |
| `TIL_PASSWORD` | ✅ | 쓰기 권한 비밀번호 |
| `SESSION_SECRET` | 권장 | 세션 서명 키. `openssl rand -base64 32`. 비우면 비밀번호에서 파생하는데 안전하지 않다 (위 참고) |
| `SESSION_EPOCH` | | 기본 `1`. 올리면 이미 나간 세션이 전부 무효가 된다 |
| `TURSO_DATABASE_URL` | `//:til` 은 ✅ | `libsql://NAME.turso.io`. `//:til_local` 은 비우면 로컬 SQLite 파일 사용 |
| `TURSO_AUTH_TOKEN` | | Turso 인증 토큰 |
| `SQLITE_PATH` | | 로컬 파일 경로 (기본 `til.db`). `//:til_local` 만 |
| `PORT` | | 기본 `8080`. Cloud Run이 자동 주입 |
| `TZ` | | 표시용 시간대 (기본 `Asia/Seoul`). `Asia/Seoul`, `UTC`, 또는 `+09:00` 같은 오프셋만 받는다. Rattle 에 시간대 DB 가 없어서 그 밖의 지역 이름이면 시작하지 않는다 |
| `INSECURE_COOKIES` | | 값이 있으면 쿠키 `Secure` 해제. **로컬 전용** |
| `TIL_LOG` | | 로그 레벨 (기본 `info`). `info,keratine=warn` 처럼 로거 이름별로 줄 수 있다 |

## 라우트

| 메서드 | 경로 | 인증 | 응답 |
| --- | --- | --- | --- |
| GET | `/` | | 전체 페이지 |
| GET | `/login`, POST `/login`, POST `/logout` | | 세션 |
| GET | `/entries/{id}` | | 항목 조각 (수정 취소용) |
| GET | `/entries/{id}/edit` | ✅ | 편집 폼 조각 |
| POST | `/entries` | ✅ | 새 항목 + 입력폼 초기화 (OOB 스왑) |
| PUT | `/entries/{id}` | ✅ | 갱신된 항목 조각 |
| DELETE | `/entries/{id}` | ✅ | 빈 본문 → htmx가 항목 제거 |
| POST | `/preview` | ✅ | 마크다운 실시간 미리보기 |
| GET | `/static/*` | | 바이너리에 들어 있는 `static/` 의 파일 |
| GET | `/sw.js` | | 서비스 워커 (루트 스코프용) |
| GET | `/healthz`, `/health` | | `ok`. Cloud Run 앞단 Google Frontend 가 **정확히 `/healthz`** 만 가로채 자체 404 를 돌려주므로 `/health` 를 함께 연다 |

## PWA

`static/manifest.webmanifest` 와 서비스 워커로 홈 화면 설치를 지원합니다.

- **서비스 워커는 `/sw.js` 로 서빙합니다.** 워커의 제어 범위는 스크립트가 놓인 경로 아래로
  제한되므로, `/static/sw.js` 였다면 정적 파일만 다룰 수 있습니다. 파일 자체는 `static/`
  안에 두고 `/sw.js` 라우트가 루트 경로에서 내려줍니다.
- **정적 자원은 stale-while-revalidate.** 파일명에 해시를 붙이는 빌드 단계가 없어서,
  cache-first + 수동 버전 올리기는 언젠가 잊어버리면 낡은 CSS 가 계속 남습니다. 캐시 이름
  (`til-v1`)은 활성화 시 옛 캐시를 지우는 용도로만 씁니다.
- **페이지는 network-first**, 실패하면 마지막으로 받아둔 같은 페이지, 그것도 없으면
  `static/offline.html` 을 보여줍니다. htmx 조각(`/entries/...`)과 쓰기 요청은 캐시하지
  않고 그대로 네트워크로 보냅니다.
- 오프라인에서 보이는 페이지는 캐시된 사본이라 로그인 상태의 수정/삭제 버튼이 함께
  남아 있을 수 있습니다. 눌러도 요청이 나가지 않을 뿐이고, 혼자 쓰는 앱이라 그대로 뒀습니다.

아이콘은 `static/icon-*.png` 입니다. 다시 만들려면 `scripts/gen-icons.py` 를 실행하세요.

## 보안 메모

- 세션 쿠키는 HMAC-SHA256 서명 + 만료시각 포함, `HttpOnly` / `SameSite=Lax` / `Secure`.
  `SameSite=Lax` 라서 외부 사이트가 POST/PUT/DELETE 를 대신 쏘지 못합니다.
- 비밀번호 비교는 양쪽을 SHA-256 으로 해시한 뒤 `kera_aead::equal_in_constant_time` 으로 해서
  타이밍으로 비밀번호도 그 길이도 새지 않습니다.
- 마크다운 렌더러는 이 저장소에서 만들어 [rattle-mark](https://github.com/benelog/rattle-mark) 로
  옮겼습니다. goldmark(GFM, hard wrap) + bluemonday 를 거친 Go 버전의 출력을 따라 만들었습니다. CommonMark 명세 예제 652개, goldmark 확장 테스트 120개, 이 사이트의 글 17개가
  Go 버전과 바이트 단위로 같습니다. 텍스트는 모두 이스케이프하고, 원시 HTML 은 버리며, 링크와
  이미지에는 `http`, `https`, `mailto` 와 상대 URL 만 내보냅니다. 다른 곳에서 복사해 온 마크다운에
  `<script>` 나 `javascript:` 가 섞여도 걸러집니다. rattle-mark 는 이 부분을 증명합니다. `render` 가
  쓰는 HTML 은 정해진 태그, 이스케이프한 텍스트, 허용된 속성으로만 이루어지고, panic 하지 않으며
  항상 끝난다는 것을 빌드가 확인합니다. Go 버전과 출력이 같은지는 여전히 테스트가 봅니다.
- Go 버전과 다른 점은 악의적인 입력에 대한 상한입니다. 인용과 목록은 64단계까지만 중첩되고,
  참조 링크가 불어나는 양과 표의 빈 칸 수에 한도가 있으며, 본문은 256KB 까지만 받습니다
  (rattle-mark 의 `src/lib.rt` 문서 주석에 목록이 있습니다).
- **증명되는 것은 메모리 안전입니다.** 이 저장소의 crate 는 모두 Rattle 의 Rust 방언(`.rs`)으로
  쓰였고 계약(contract)은 없습니다. 요청이 서버로 하여금 읽거나 써서는 안 되는 메모리를 건드리게
  할 수 없다는 것은 빌드가 증명하지만, 라우트가 올바르게 답하는지는 테스트가 봅니다.
- **panic 은 프로세스를 끝냅니다.** Rattle 에는 unwinding 이 없어서 핸들러 하나의 panic 이 서버
  전체를 내립니다(Cloud Run 이 다시 띄웁니다). 그래서 입력이 닿는 경로에서는 `unwrap`, 범위를
  벗어날 수 있는 인덱스, 넘칠 수 있는 산술을 쓰지 않았습니다.
