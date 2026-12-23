import fcntl
import os
import pty
import select
import struct
import subprocess
import termios
import unittest

BINARY = "target/debug/boodo"


class TerminalTests(unittest.TestCase):
    def test_redirected_output(self):
        result = subprocess.run([BINARY], capture_output=True, timeout=5)
        self.assertNotEqual(result.returncode, 0)
        self.assertEqual(result.stdout, b"")
        for option in ("--help", "--version"):
            result = subprocess.run([BINARY, option], capture_output=True, check=True)
            self.assertTrue(result.stdout)

    def test_sigterm_restores_terminal(self):
        master, slave = pty.openpty()
        self.addCleanup(os.close, master)
        self.addCleanup(os.close, slave)
        fcntl.ioctl(slave, termios.TIOCSWINSZ, struct.pack("HHHH", 12, 50, 0, 0))
        original = termios.tcgetattr(slave)
        with subprocess.Popen([BINARY], stdin=slave, stdout=slave, start_new_session=True) as process:
            try:
                self.assertTrue(select.select([master], [], [], 5)[0])
                self.assertIn(b"\x1b[?1049h", os.read(master, 8192))
                process.terminate()
                self.assertEqual(process.wait(timeout=5), 0)
                flags = termios.ECHO | termios.ICANON | termios.ISIG
                self.assertEqual(termios.tcgetattr(slave)[3] & flags, original[3] & flags)
                self.assertTrue(select.select([master], [], [], 1)[0])
                self.assertIn(b"\x1b[?1049l", os.read(master, 8192))
            finally:
                if process.poll() is None:
                    process.kill()


if __name__ == "__main__":
    unittest.main()
