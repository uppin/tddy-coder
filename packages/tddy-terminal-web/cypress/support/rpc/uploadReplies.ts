import { create } from "@bufbuild/protobuf";
import { UploadSessionFileChunkResponseSchema } from "tddy-client-web/gen/session_files_pb";

/** What the daemon answers an upload chunk with: the file's host path, empty until the last chunk. */
export function anUploadChunkReply(hostPath: string) {
  return create(UploadSessionFileChunkResponseSchema, { hostPath });
}
