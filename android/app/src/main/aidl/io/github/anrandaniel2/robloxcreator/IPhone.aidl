package io.github.anrandaniel2.robloxcreator;

/** What runs in Shizuku's process, with the rights of adb's shell. */
interface IPhone {
    // Shizuku calls this one to end the service; its number is fixed.
    void destroy() = 16777114;

    /** JSON: exit, output, errors. */
    String run(String command, int seconds) = 1;

    /** Ends whatever is running. */
    void stop() = 2;
}
