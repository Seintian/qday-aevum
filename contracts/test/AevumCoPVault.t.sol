// SPDX-License-Identifier: Apache-2.0
pragma solidity ^0.8.28;

import "../src/AevumCoPVault.sol";

/// @notice Lightweight mock tUSD8 ERC-20 for local Foundry unit & fuzz tests.
contract MockTUsd8 is IERC20 {
    mapping(address => uint256) public balanceOf;
    mapping(address => mapping(address => uint256)) public allowance;

    function mint(address to, uint256 value) external {
        balanceOf[to] += value;
    }

    function approve(address spender, uint256 value) external returns (bool) {
        allowance[msg.sender][spender] = value;
        return true;
    }

    function transfer(address to, uint256 value) external returns (bool) {
        require(balanceOf[msg.sender] >= value, "insufficient");
        balanceOf[msg.sender] -= value;
        balanceOf[to] += value;
        return true;
    }

    function transferFrom(address from, address to, uint256 value) external returns (bool) {
        require(balanceOf[from] >= value, "insufficient");
        require(allowance[from][msg.sender] >= value, "allowance");
        allowance[from][msg.sender] -= value;
        balanceOf[from] -= value;
        balanceOf[to] += value;
        return true;
    }
}

interface Vm {
    function prank(address msgSender) external;
    function warp(uint256 newTimestamp) external;
    function expectRevert(bytes4 selector) external;
}

contract AevumCoPVaultTest {
    Vm private constant VM = Vm(address(uint160(uint256(keccak256("hevm cheat code")))));

    MockTUsd8 private token;
    AevumCoPVault private vault;

    address private constant EMPLOYER = address(0x1111);
    address private constant ALICE = address(0x2222);
    address private constant SPOOF = address(0x3333);

    bytes32 private constant ALICE_COMMIT = keccak256("alice treasury ltd:qday-2026");

    function setUp() public {
        token = new MockTUsd8();
        vault = new AevumCoPVault(address(token));
        token.mint(EMPLOYER, 100_000_000);
        VM.prank(ALICE);
        vault.registerPayee(ALICE_COMMIT, keccak256("alice"));
    }

    function testConstructorRevertsOnZeroToken() public {
        VM.expectRevert(AevumCoPVault.ZeroAddress.selector);
        new AevumCoPVault(address(0));
    }

    function testRegisterRevertsOnZeroCommitment() public {
        VM.prank(ALICE);
        VM.expectRevert(AevumCoPVault.PayeeNotVerified.selector);
        vault.registerPayee(bytes32(0), keccak256("alice"));
    }

    function testGuardedPaymentRevertsOnPoisonedPayee() public {
        VM.prank(EMPLOYER);
        token.approve(address(vault), 1_000_000);
        VM.prank(EMPLOYER);
        VM.expectRevert(AevumCoPVault.PayeeNotVerified.selector);
        vault.createGuardedPayment(SPOOF, 1_000_000, ALICE_COMMIT, uint64(block.timestamp + 3600));
    }

    function testGuardedPaymentRevertsOnZeroAddressZeroAmountAndPastExpiry() public {
        VM.prank(EMPLOYER);
        VM.expectRevert(AevumCoPVault.ZeroAddress.selector);
        vault.createGuardedPayment(address(0), 1_000, ALICE_COMMIT, uint64(block.timestamp + 60));

        VM.prank(EMPLOYER);
        VM.expectRevert(AevumCoPVault.ZeroAmount.selector);
        vault.createGuardedPayment(ALICE, 0, ALICE_COMMIT, uint64(block.timestamp + 60));

        VM.prank(EMPLOYER);
        VM.expectRevert(AevumCoPVault.InvalidSchedule.selector);
        vault.createGuardedPayment(ALICE, 1_000, ALICE_COMMIT, uint64(block.timestamp));
    }

    function testGuardedPaymentClaimAuthAndDoubleClaimRevert() public {
        VM.prank(EMPLOYER);
        token.approve(address(vault), 1_000_000);
        VM.prank(EMPLOYER);
        uint256 id = vault.createGuardedPayment(ALICE, 1_000_000, ALICE_COMMIT, uint64(block.timestamp + 3600));

        // Unauthorized claimer reverts
        VM.prank(SPOOF);
        VM.expectRevert(AevumCoPVault.Unauthorized.selector);
        vault.confirmAndClaim(id);

        // Legitimate payee claims
        VM.prank(ALICE);
        vault.confirmAndClaim(id);
        require(token.balanceOf(ALICE) == 1_000_000, "alice balance mismatch");

        // Double claim reverts
        VM.prank(ALICE);
        VM.expectRevert(AevumCoPVault.AlreadySettled.selector);
        vault.confirmAndClaim(id);
    }

    function testCancelExpiredRevertsEarlyAndRefundsAfterExpiry() public {
        VM.warp(1_000);
        VM.prank(EMPLOYER);
        token.approve(address(vault), 2_000_000);
        VM.prank(EMPLOYER);
        uint256 id = vault.createGuardedPayment(ALICE, 2_000_000, ALICE_COMMIT, 2_000);

        VM.prank(EMPLOYER);
        VM.expectRevert(AevumCoPVault.NotExpired.selector);
        vault.cancelExpired(id);

        VM.warp(2_000);
        VM.prank(SPOOF);
        VM.expectRevert(AevumCoPVault.Unauthorized.selector);
        vault.cancelExpired(id);

        VM.prank(EMPLOYER);
        vault.cancelExpired(id);
        require(token.balanceOf(EMPLOYER) == 100_000_000, "employer refund mismatch");
    }

    function testBatchGuardedPayAtomicityAndValidation() public {
        address[] memory emptyA = new address[](0);
        uint256[] memory emptyAmt = new uint256[](0);
        bytes32[] memory emptyC = new bytes32[](0);
        VM.prank(EMPLOYER);
        VM.expectRevert(AevumCoPVault.InvalidBatch.selector);
        vault.batchGuardedPay(emptyA, emptyAmt, emptyC);

        // Mixed valid + spoofed payee reverts entire batch atomically
        address[] memory recips = new address[](2);
        recips[0] = ALICE;
        recips[1] = SPOOF;
        uint256[] memory amts = new uint256[](2);
        amts[0] = 500_000;
        amts[1] = 500_000;
        bytes32[] memory comms = new bytes32[](2);
        comms[0] = ALICE_COMMIT;
        comms[1] = ALICE_COMMIT;

        VM.prank(EMPLOYER);
        token.approve(address(vault), 1_000_000);
        VM.prank(EMPLOYER);
        VM.expectRevert(AevumCoPVault.PayeeNotVerified.selector);
        vault.batchGuardedPay(recips, amts, comms);
        require(token.balanceOf(ALICE) == 0, "atomic rollback failed");
    }

    function testVestingStreamConservationOnRevokeAndDoubleRevokeRevert() public {
        VM.warp(1_000);
        VM.prank(EMPLOYER);
        token.approve(address(vault), 10_000_000);
        VM.prank(EMPLOYER);
        uint256 sid = vault.createStream(ALICE, 10_000_000, ALICE_COMMIT, 1_000, 1_250, 2_000);

        // Pre-cliff claimable is 0 -> claim reverts
        VM.warp(1_249);
        VM.prank(ALICE);
        VM.expectRevert(AevumCoPVault.ZeroAmount.selector);
        vault.claimStream(sid);

        VM.warp(1_500);
        VM.prank(EMPLOYER);
        vault.revokeStream(sid);

        require(token.balanceOf(ALICE) == 5_000_000, "alice vested mismatch");
        require(token.balanceOf(EMPLOYER) == 95_000_000, "employer refund mismatch");

        VM.prank(EMPLOYER);
        VM.expectRevert(AevumCoPVault.AlreadySettled.selector);
        vault.revokeStream(sid);
    }

    function testFuzz_VestingConservation(uint64 totalRaw, uint64 warpDelta) public {
        uint256 total = uint256(totalRaw % 50_000_000) + 1;
        uint64 nowTs = 1_000 + (warpDelta % 2_000);

        VM.warp(1_000);
        VM.prank(EMPLOYER);
        token.approve(address(vault), total);
        VM.prank(EMPLOYER);
        uint256 sid = vault.createStream(ALICE, total, ALICE_COMMIT, 1_000, 1_250, 2_000);

        VM.warp(nowTs);
        uint256 empBefore = token.balanceOf(EMPLOYER);
        uint256 aliceBefore = token.balanceOf(ALICE);
        VM.prank(EMPLOYER);
        vault.revokeStream(sid);

        uint256 aliceGain = token.balanceOf(ALICE) - aliceBefore;
        uint256 empGain = token.balanceOf(EMPLOYER) - empBefore;
        require(aliceGain + empGain == total, "conservation violated");
    }
}
