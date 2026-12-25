# Deploy the browser viewer

Eye runs as one stateless HTTP service. The image contains the Axum server, compiled TypeScript and Tailwind assets, WebGPU and WebGL2 bundles, portfolio CSVs and the published event archive. Each visitor’s browser performs the FFT calculations and renders the chart. The server can run on a CPU-only instance with a read-only filesystem.

Refresh historical events before building the image, or include the optional `events/` directory alongside `portfolio.csv` in a mounted snapshot. The server serves the archive as static files. Use `scripts/check-deployment.py --require-events` with the viewer URL to check the index and a shard from each available source type. [Event import and coverage](events.md)

## Container settings

| Setting | Value |
| --- | --- |
| Ingress | Forward HTTP to container port `8080`. Terminate HTTPS at the platform for browser WebGPU support. |
| Listen address | The image sets `PORT=8080` and listens on all interfaces. Providers can override `PORT`. An explicit `EYE_BIND` takes precedence. |
| Health check | Send `GET /healthz` on the serving port. A ready server responds with HTTP 200 and `ok`. |
| Shutdown | Send SIGTERM to stop accepting connections and allow in-flight requests to finish. |
| Data | The image serves `/app/data` at `/data`. Anyone who can use the viewer can download the portfolio and price histories. |

To use your own snapshot locally, mount a directory containing `portfolio.csv` and `prices/` at `/app/data`. For an image-based deployment, change the CSVs in the repository and rebuild. Docker reuses the compiled viewer and server layers when only the data changes.

```sh
docker run --rm --read-only -p 127.0.0.1:8080:8080 \
  --mount "type=bind,src=$PWD/data,dst=/app/data,readonly" eye:local
```

## Deploy on Railway

Connect the service to this repository and keep the repository root as the build directory. Railway detects the Dockerfile and uses its entrypoint. Set the service health check path to `/healthz`. The server reads Railway’s `PORT` at startup.

The Dockerfile uses standard Docker layer caching so the same file can build in any Railway service. Railway requires service-specific IDs for explicit cache mounts. [Railway Dockerfile reference](https://docs.railway.com/builds/dockerfiles)

## Example deployment on Google Cloud Run

Use an authenticated Google Cloud CLI, a project with billing and the Cloud Run and Artifact Registry APIs enabled, and a Docker-format Artifact Registry repository. Your account needs permission to push images, deploy the service and invoke it. Replace the example values with yours and choose a new tag for each release.

```sh
PROJECT_ID='your-project-id'
REGION='us-central1'
REPOSITORY='your-docker-repository'
TAG='poc-1'
IMAGE="$REGION-docker.pkg.dev/$PROJECT_ID/$REPOSITORY/eye:$TAG"

gcloud auth configure-docker "$REGION-docker.pkg.dev"
docker buildx build --platform linux/amd64 --tag "$IMAGE" --push .
gcloud run deploy eye --project "$PROJECT_ID" --region "$REGION" \
  --image "$IMAGE" --port 8080 --no-allow-unauthenticated \
  --startup-probe=httpGet.path=/healthz,httpGet.port=8080,periodSeconds=5,timeoutSeconds=2,failureThreshold=6
```

Cloud Run expects a Linux x86-64 image. Specifying the platform also works when building on Apple Silicon. The example requires authentication because the image serves the portfolio manifest and prices. [Cloud Run container contract](https://docs.cloud.google.com/run/docs/container-contract) · [Deployment flags](https://docs.cloud.google.com/sdk/gcloud/reference/run/deploy)

Start an authenticated local proxy for the deployed revision, then open the [proxied viewer](http://127.0.0.1:8081/).

```sh
gcloud run services proxy eye --project "$PROJECT_ID" --region "$REGION" --port 8081
```

To check the deployment through the proxy, run the smoke test in another terminal. It checks the health endpoint, viewer page, static controls, every CSV listed in the manifest and both compressed renderer bundles. Use port 8080 to run the same test against the local container. Open the [WebGL2 viewer](http://127.0.0.1:8081/?renderer=webgl2) to exercise the fallback.

```sh
python3 scripts/check-deployment.py http://127.0.0.1:8081
```
