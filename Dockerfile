# Rattle 컴파일러는 릴리스가 없고 소스에서 부트스트랩하는 데 몇 시간이 걸려서, Cloud Build 안에서는
# 빌드할 수 없다. 그래서 바이너리는 scripts/deploy.sh 가 로컬에서 bazel 로 빌드·증명해 dist/til 에
# 두고, 이미지는 그것을 담기만 한다.
#
# //:til 은 C 를 링크하지 않는 정적 실행 파일이라 libc 가 없는 이미지에서 그대로 돈다.
# distroless/static 에는 Turso 에 TLS 로 붙을 때 필요한 CA 번들(/etc/ssl/certs/ca-certificates.crt)이 들어 있다.
FROM gcr.io/distroless/static-debian12:nonroot
COPY dist/til /til
ENV PORT=8080
EXPOSE 8080
USER nonroot:nonroot
ENTRYPOINT ["/til"]
