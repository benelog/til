#!/usr/bin/env bash
# 로컬에서 빌드·증명한 바이너리를 Cloud Run 에 배포한다.
#
#   ./scripts/deploy.sh                                # 도쿄 서비스(til-tokyo)에 배포하고 트래픽을 넘긴다
#   ./scripts/deploy.sh --no-traffic --tag canary      # 트래픽 없이 올려서 태그 URL 로 먼저 확인한다
#   SERVICE=til REGION=asia-northeast3 ./scripts/deploy.sh   # 롤백용 서울 서비스
#
# Rattle 컴파일러를 Cloud Build 안에서 만들 수 없어서(릴리스가 없고 부트스트랩에 몇 시간이 걸린다)
# 빌드는 이 머신에서 하고, Cloud Build 는 dist/til 을 이미지에 담기만 한다.
# 환경변수(TURSO_*, TIL_PASSWORD, SESSION_SECRET, TZ)는 서비스에 남아 리비전 간에 유지되므로 넘기지 않는다.
set -euo pipefail
cd "$(dirname "$0")/.."

# gcloud 가 PATH 에 없으면 기본 설치 경로를 잡아준다.
command -v gcloud >/dev/null 2>&1 || PATH="$HOME/google-cloud-sdk/bin:$PATH"

SERVICE="${SERVICE:-til-tokyo}"
REGION="${REGION:-asia-northeast1}"
PROJECT="${PROJECT:-benelog}"

echo "== 증명과 테스트 =="
bazel test //...

echo "== 배포용 바이너리 =="
bazel build //:til
mkdir -p dist
cp -f bazel-bin/til dist/til
chmod 755 dist/til
ls -l dist/til

echo "== Cloud Run 배포: $SERVICE ($REGION) =="
# gen2 여야 한다. gen1(gVisor)에서는 Rattle 표준 라이브러리의 DNS 조회가 "no name server answered" 로
# 실패해서 Turso 호스트를 찾지 못하고 컨테이너가 뜨지 않는다.
gcloud run deploy "$SERVICE" --source . --region "$REGION" --project "$PROJECT" \
  --execution-environment gen2 "$@"
