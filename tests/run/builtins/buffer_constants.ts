import buffer, { constants, kStringMaxLength } from "buffer";
console.log(constants.MAX_LENGTH > 0, constants.MAX_STRING_LENGTH === kStringMaxLength, buffer.constants === constants);
